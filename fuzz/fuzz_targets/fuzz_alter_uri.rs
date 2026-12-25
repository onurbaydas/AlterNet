//! `alter://` addresses, as typed by users and found in pages.
#![no_main]

use alternet_core::names::{Address, Root, percent_decode, percent_encode, site_uri};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|text: &str| {
    if let Some(decoded) = percent_decode(text) {
        let encoded = percent_encode(&decoded, b"/");
        assert_eq!(percent_decode(&encoded).as_deref(), Some(&*decoded));
    }
    let Ok(address) = Address::parse(text) else {
        return;
    };
    assert!(address.path.starts_with('/'));
    assert!(!address.path.contains('\0'));
    // The address shown for a site must lead back to the same key.
    if let Root::Key(author) = &address.root {
        let uri = site_uri(author, &address.path);
        let again = Address::parse(&uri).expect("own addresses are valid");
        assert_eq!(again.root, address.root);
        assert!(again.subnames.is_empty());
    }
});
