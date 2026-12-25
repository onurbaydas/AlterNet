//! Signed records from the DHT.
//!
//! Random bytes never carry a valid signature, so payloads are also signed
//! with a fixed key to reach the checks behind the signature.
#![no_main]

use alternet_core::libp2p::identity::Keypair;
use alternet_core::record::{Manifest, NameList, RecordKind, SignedRecord, TrustList, Zone};
use alternet_core::util::decode;
use libfuzzer_sys::fuzz_target;
use serde::{Serialize, de::DeserializeOwned};
use std::sync::LazyLock;

static KEY: LazyLock<Keypair> =
    LazyLock::new(|| Keypair::ed25519_from_bytes([7; 32]).expect("32 bytes are a key"));

fn signed<T: Serialize + DeserializeOwned>(kind: RecordKind, topic: &str, payload: &[u8]) {
    let Ok(payload) = decode::<T>(payload) else {
        return;
    };
    let Ok(record) = SignedRecord::create(&KEY, kind, topic, 1, &payload) else {
        return;
    };
    let bytes = record.to_bytes().expect("a record can be encoded");
    if let Ok(opened) = SignedRecord::open_for_key(&record.key(), &bytes) {
        assert_eq!(opened, record);
        assert!(!opened.supersedes(&record));
    }
}

fuzz_target!(|data: &[u8]| {
    if let Ok(record) = SignedRecord::from_bytes(data) {
        let bytes = record.to_bytes().expect("a decoded record can be encoded");
        assert_eq!(
            SignedRecord::from_bytes(&bytes).expect("still valid"),
            record
        );
    }
    let Some((selector, payload)) = data.split_first() else {
        return;
    };
    match selector % 4 {
        0 => signed::<Manifest>(RecordKind::Manifest, "", payload),
        1 => signed::<NameList>(RecordKind::Names, "", payload),
        2 => signed::<TrustList>(RecordKind::Trust, "", payload),
        _ => signed::<Zone>(RecordKind::Zone, "docs", payload),
    }
});
