//! Messages between two nodes: requests, responses and onion packets.
#![no_main]

use alternet_core::crypto::{SealedBox, SecretKey, seal_to, x25519_public};
use alternet_core::exchange::{ExitRequest, ExitResponse, Request, Response, Wire, expect_block};
use alternet_core::onion::{OnionPacket, peel};
use alternet_core::types::Cid;
use alternet_core::util::{decode, encode};
use libfuzzer_sys::fuzz_target;
use serde::Serialize;

const SECRET: [u8; 32] = [7; 32];

/// Same encoding as [`OnionPacket`], whose fields are private.
#[derive(Serialize)]
struct Packet {
    sealed: SealedBox,
    #[serde(with = "serde_bytes")]
    pad: Vec<u8>,
}

fn request(request: &Request) {
    match request {
        Request::PushPosts { posts, .. } => {
            for post in posts {
                let _ = post.verify();
            }
        }
        Request::Onion(packet) => {
            let _ = peel(&SecretKey::new(SECRET), packet);
        }
        _ => {}
    }
}

fn response(response: Response) {
    match response {
        Response::Records(records) => {
            for record in records {
                let _ = record.verify();
            }
        }
        Response::Posts(posts) => {
            for post in posts {
                let _ = post.verify();
            }
        }
        other => {
            let _ = expect_block(&Cid([0; 32]), other);
        }
    }
}

fuzz_target!(|data: &[u8]| {
    if let Ok(wire) = decode::<Wire>(data) {
        let _ = wire.unpack::<Request>();
        let _ = wire.unpack::<Response>();
    }
    let Some((selector, body)) = data.split_first() else {
        return;
    };
    match selector % 5 {
        0 => {
            if let Ok(message) = decode::<Request>(body) {
                request(&message);
                let wire = Wire::pack(&message).expect("a decoded request can be packed");
                wire.unpack::<Request>().expect("and unpacked again");
            }
        }
        1 => {
            if let Ok(message) = decode::<Response>(body) {
                response(message);
            }
        }
        2 => drop(decode::<ExitRequest>(body)),
        3 => drop(decode::<ExitResponse>(body)),
        // A layer that decrypts correctly but contains arbitrary bytes.
        _ => {
            let sealed = seal_to(&x25519_public(&SECRET), body).expect("the key is valid");
            let packet = Packet {
                sealed,
                pad: Vec::new(),
            };
            let bytes = encode(&packet).expect("a packet can be encoded");
            let packet: OnionPacket = decode(&bytes).expect("the encodings agree");
            let _ = peel(&SecretKey::new(SECRET), &packet);
        }
    }
});
