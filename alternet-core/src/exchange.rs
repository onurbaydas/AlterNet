//! Messages exchanged directly between two nodes.
//!
//! Every message travels as [`Wire`], padded to a size bucket so that its
//! length on the network says little about its content.

use crate::board::Post;
use crate::error::{AlterNetError, Result};
use crate::onion::OnionPacket;
use crate::record::SignedRecord;
use crate::types::{Cid, MAX_BLOCK_SIZE};
use crate::util::{decode, encode, os_random};
use libp2p::PeerId;
use serde::{Deserialize, Serialize};

pub const EXCHANGE_PROTOCOL: &str = "/alternet/exchange/2.0.0";
/// Largest request on the wire. Posts are the largest thing a request carries.
pub const MAX_REQUEST_SIZE: u64 = 512 * 1024;
pub const MAX_RESPONSE_SIZE: u64 = (MAX_BLOCK_SIZE + 128 * 1024) as u64;
/// Posts per message.
pub const MAX_POSTS: usize = 32;
/// Manifests per tag answer.
pub const MAX_MANIFESTS: usize = 20;
/// Post ids a requester may list as already known.
pub const MAX_KNOWN: usize = crate::board::MAX_POSTS;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Request {
    Block(Cid),
    /// Newest manifest of a site.
    Manifest(crate::identity::Author),
    /// Manifests carrying a tag.
    Tag(String),
    /// Posts of a board the requester does not know yet.
    Posts {
        board: String,
        known: Vec<Cid>,
    },
    PushPosts {
        board: String,
        posts: Vec<Post>,
    },
    Onion(OnionPacket),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Response {
    Block(#[serde(with = "serde_bytes")] Vec<u8>),
    Records(Vec<SignedRecord>),
    Posts(Vec<Post>),
    Ok,
    NotFound,
    /// The node is over its limits; try again later or elsewhere.
    Busy,
    /// Answer to an onion packet, encrypted once per relay.
    Onion(#[serde(with = "serde_bytes")] Vec<u8>),
}

/// What the last relay of an onion route does for the anonymous requester.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ExitRequest {
    /// Forward `request` to `peer` (onion packets cannot be nested here).
    Exchange {
        #[serde(with = "serde_bytes")]
        peer: Vec<u8>,
        request: Box<Request>,
    },
    GetRecords([u8; 32]),
    FindProviders([u8; 32]),
}

impl ExitRequest {
    pub fn exchange(peer: &PeerId, request: Request) -> Self {
        Self::Exchange {
            peer: peer.to_bytes(),
            request: Box::new(request),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ExitResponse {
    Exchange(Response),
    Records(Vec<SignedRecord>),
    Providers(Vec<serde_bytes::ByteBuf>),
    Failed,
}

/// Padded envelope for all messages.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Wire {
    #[serde(with = "serde_bytes")]
    body: Vec<u8>,
    #[serde(with = "serde_bytes")]
    pad: Vec<u8>,
}

impl Wire {
    pub fn pack<T: Serialize>(message: &T) -> Result<Self> {
        let body = encode(message)?;
        let pad = padding_for(body.len());
        Ok(Self { body, pad })
    }

    pub fn unpack<T: serde::de::DeserializeOwned>(&self) -> Result<T> {
        decode(&self.body)
    }

    #[cfg(test)]
    fn len(&self) -> usize {
        self.body.len() + self.pad.len()
    }
}

/// Size buckets: 1 KiB steps up to 16 KiB, then 16 KiB steps.
pub fn padded_len(len: usize) -> usize {
    let step = if len <= 16 * 1024 { 1024 } else { 16 * 1024 };
    len.div_ceil(step).max(1) * step
}

fn padding_for(len: usize) -> Vec<u8> {
    // Connections are encrypted, so only the length of the padding matters.
    vec![0; padded_len(len) - len]
}

/// Response to a request, checked against what was asked for.
pub fn expect_block(cid: &Cid, response: Response) -> Result<Vec<u8>> {
    match response {
        Response::Block(data) if data.len() <= MAX_BLOCK_SIZE => {
            cid.check(&data)?;
            Ok(data)
        }
        Response::Busy => Err(AlterNetError::Network("the peer is busy".into())),
        _ => Err(AlterNetError::BlockNotFound(cid.to_string())),
    }
}

/// A request for a random block, sent as cover traffic.
pub fn cover_request() -> Request {
    Request::Block(Cid(os_random()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_messages_have_equal_size() {
        let a = Wire::pack(&Request::Block(Cid::of(b"a"))).unwrap();
        let b = Wire::pack(&Request::Tag("music".into())).unwrap();
        let c = Wire::pack(&Response::NotFound).unwrap();
        assert_eq!(a.len(), 1024);
        assert_eq!(a.len(), b.len());
        assert_eq!(a.len(), c.len());
        assert!(matches!(a.unpack::<Request>().unwrap(), Request::Block(_)));
    }

    #[test]
    fn full_blocks_fit_the_wire_limit() {
        let wire = Wire::pack(&Response::Block(vec![0; MAX_BLOCK_SIZE])).unwrap();
        assert!((encode(&wire).unwrap().len() as u64) < MAX_RESPONSE_SIZE);
    }

    #[test]
    fn substituted_blocks_are_refused() {
        let cid = Cid::of(b"right");
        assert!(expect_block(&cid, Response::Block(b"right".to_vec())).is_ok());
        assert!(expect_block(&cid, Response::Block(b"wrong".to_vec())).is_err());
        assert!(expect_block(&cid, Response::NotFound).is_err());
    }
}
