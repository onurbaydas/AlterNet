//! Onion packets: a request passed through several relays.
//!
//! The sender wraps the request once per relay. Each relay removes one layer
//! and learns only its neighbours; the last one ("exit") performs the request.
//! Every layer also carries a fresh reply key, with which that relay encrypts
//! the answer on the way back. The entry relay therefore knows who asks but not
//! what, and the exit knows what is asked but not by whom.
//!
//! Relays that cooperate, or somebody who watches both ends, can still link
//! the two by timing.

use crate::crypto::{self, SealedBox, SecretKey};
use crate::error::{AlterNetError, Result};
use crate::exchange::ExitRequest;
use crate::util::{decode, encode, os_random};
use libp2p::PeerId;
use serde::{Deserialize, Serialize};

pub const MIN_HOPS: usize = 2;
pub const MAX_HOPS: usize = 4;
/// Every packet is padded to this size on every link.
pub const PACKET_SIZE: usize = 16 * 1024;
/// Largest request that still fits after wrapping.
const MAX_INNER: usize = 12 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OnionPacket {
    sealed: SealedBox,
    #[serde(with = "serde_bytes")]
    pad: Vec<u8>,
}

impl OnionPacket {
    fn new(sealed: SealedBox) -> Self {
        let pad = vec![0; PACKET_SIZE.saturating_sub(sealed.ciphertext.len())];
        Self { sealed, pad }
    }
}

#[derive(Serialize, Deserialize)]
struct Layer {
    reply_key: [u8; 32],
    next: Next,
}

#[derive(Serialize, Deserialize)]
enum Next {
    Forward {
        #[serde(with = "serde_bytes")]
        peer: Vec<u8>,
        sealed: SealedBox,
    },
    Exit(ExitRequest),
}

/// A relay chosen for a route.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Relay {
    pub peer: PeerId,
    pub key: [u8; 32],
}

/// Reply keys of a route, first relay first.
pub struct ReplyKeys(Vec<SecretKey>);

pub fn wrap(route: &[Relay], request: ExitRequest) -> Result<(OnionPacket, ReplyKeys)> {
    if !(MIN_HOPS..=MAX_HOPS).contains(&route.len()) {
        return Err(AlterNetError::Network(format!(
            "an onion route needs {MIN_HOPS} to {MAX_HOPS} relays"
        )));
    }
    let mut peers: Vec<_> = route.iter().map(|r| r.peer).collect();
    peers.sort();
    peers.dedup();
    if peers.len() != route.len() {
        return Err(AlterNetError::Network("onion route repeats a relay".into()));
    }
    if encode(&request)?.len() > MAX_INNER {
        return Err(AlterNetError::InvalidInput(
            "request is too large for an onion route".into(),
        ));
    }
    let keys: Vec<SecretKey> = route.iter().map(|_| SecretKey::new(os_random())).collect();
    let mut next = Next::Exit(request);
    let mut sealed = None;
    for (i, relay) in route.iter().enumerate().rev() {
        let layer = Layer {
            reply_key: *keys[i],
            next,
        };
        let boxed = crypto::seal_to(&relay.key, &encode(&layer)?)?;
        next = Next::Forward {
            peer: relay.peer.to_bytes(),
            sealed: boxed.clone(),
        };
        sealed = Some(boxed);
    }
    let sealed = sealed.expect("the route is not empty");
    Ok((OnionPacket::new(sealed), ReplyKeys(keys)))
}

/// What a relay has to do with a packet.
pub enum Peeled {
    Forward { peer: PeerId, packet: OnionPacket },
    Exit(ExitRequest),
}

pub fn peel(secret: &SecretKey, packet: &OnionPacket) -> Result<(Peeled, SecretKey)> {
    let layer: Layer = decode(&crypto::open_box(secret, &packet.sealed)?)?;
    let peeled = match layer.next {
        Next::Forward { peer, sealed } => Peeled::Forward {
            peer: PeerId::from_bytes(&peer)
                .map_err(|_| AlterNetError::Decode("invalid relay id".into()))?,
            packet: OnionPacket::new(sealed),
        },
        Next::Exit(request) => Peeled::Exit(request),
    };
    Ok((peeled, SecretKey::new(layer.reply_key)))
}

/// Exit relay: pads the answer to a size bucket and encrypts it.
pub fn seal_answer<T: Serialize>(key: &SecretKey, answer: &T) -> Result<Vec<u8>> {
    let mut body = encode(answer)?;
    let len = body.len();
    body.resize(crate::exchange::padded_len(len + 4) - 4, 0);
    body.extend_from_slice(&(len as u32).to_be_bytes());
    crypto::seal(key, &body)
}

/// Any other relay: adds its own layer.
pub fn seal_reply(key: &SecretKey, reply: &[u8]) -> Result<Vec<u8>> {
    crypto::seal(key, reply)
}

/// Sender: removes all layers.
pub fn open_reply<T: serde::de::DeserializeOwned>(keys: &ReplyKeys, reply: &[u8]) -> Result<T> {
    let mut data = reply.to_vec();
    for key in &keys.0 {
        data = crypto::open(key, &data)?;
    }
    let truncated = || AlterNetError::Decode("onion reply is truncated".into());
    let (body, len) = data.split_last_chunk::<4>().ok_or_else(truncated)?;
    let body = body
        .get(..u32::from_be_bytes(*len) as usize)
        .ok_or_else(truncated)?;
    decode(body)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exchange::ExitResponse;

    fn relays(n: usize) -> (Vec<SecretKey>, Vec<Relay>) {
        let secrets: Vec<_> = (0..n).map(|_| SecretKey::new(os_random())).collect();
        let route = secrets
            .iter()
            .map(|s| Relay {
                peer: PeerId::random(),
                key: crypto::x25519_public(s),
            })
            .collect();
        (secrets, route)
    }

    #[test]
    fn full_circuit_and_encrypted_reply() {
        let (secrets, route) = relays(3);
        let (mut packet, keys) = wrap(&route, ExitRequest::GetRecords([5; 32])).unwrap();
        let mut reply_keys = Vec::new();
        for (i, secret) in secrets.iter().enumerate() {
            assert_eq!(
                packet.sealed.ciphertext.len() + packet.pad.len(),
                PACKET_SIZE
            );
            let (peeled, key) = peel(secret, &packet).unwrap();
            reply_keys.push(key);
            match peeled {
                Peeled::Forward {
                    peer,
                    packet: inner,
                } => {
                    assert_eq!(peer, route[i + 1].peer);
                    packet = inner;
                }
                Peeled::Exit(request) => {
                    assert_eq!(i, 2);
                    assert!(matches!(request, ExitRequest::GetRecords(k) if k == [5; 32]));
                }
            }
        }
        let mut reply = seal_answer(&reply_keys[2], &ExitResponse::Failed).unwrap();
        reply = seal_reply(&reply_keys[1], &reply).unwrap();
        reply = seal_reply(&reply_keys[0], &reply).unwrap();
        assert!(matches!(
            open_reply(&keys, &reply).unwrap(),
            ExitResponse::Failed
        ));
        let last = reply.len() - 1;
        reply[last] ^= 1;
        assert!(open_reply::<ExitResponse>(&keys, &reply).is_err());
    }

    #[test]
    fn only_the_addressed_relay_can_peel() {
        let (secrets, route) = relays(2);
        let (packet, _) = wrap(&route, ExitRequest::GetRecords([0; 32])).unwrap();
        assert!(peel(&secrets[1], &packet).is_err());
        assert!(peel(&secrets[0], &packet).is_ok());
    }

    #[test]
    fn bad_routes_are_refused() {
        let (_, route) = relays(5);
        assert!(wrap(&route[..1], ExitRequest::GetRecords([0; 32])).is_err());
        assert!(wrap(&route, ExitRequest::GetRecords([0; 32])).is_err());
        assert!(wrap(&[route[0], route[0]], ExitRequest::GetRecords([0; 32])).is_err());
    }
}
