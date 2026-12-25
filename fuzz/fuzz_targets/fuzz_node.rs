//! Content blocks received from other nodes.
#![no_main]

use alternet_core::types::{MAX_DIR_ENTRIES, MAX_LINKS, Node, is_safe_name};
use alternet_core::util::encode;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let Ok(node) = Node::decode(data) else {
        return;
    };
    match &node {
        Node::Leaf(_) => {}
        Node::File { links, .. } => assert!((1..=MAX_LINKS).contains(&links.len())),
        Node::Directory(entries) => {
            assert!(entries.len() <= MAX_DIR_ENTRIES);
            assert!(entries.iter().all(|e| is_safe_name(&e.name)));
        }
    }
    let _ = node.children();
    let bytes = encode(&node).expect("a decoded block can be encoded");
    // The canonical form may be larger than a sloppy one, never different.
    if let Ok(again) = Node::decode(&bytes) {
        assert_eq!(again, node);
    }
});
