use crate::contract::*;

fn input(ttl: Option<u64>, public: bool, burn: bool, bytes: usize) -> Create {
    let iv = "abcdefghijklmnop:";
    Create { payload: format!("{}{}", iv, "a".repeat(bytes - iv.len())), delete_after_reading: burn, ttl_in_seconds: ttl, encryption_algorithm: "aes-256-gcm".into(), serialization_format: "cbor-array".into(), is_public: public }
}

#[test]
fn exact_capacity_and_expiry_boundary() {
    // Ciphertext suffix must have legal unpadded base64url length; the first
    // valid envelope at or above the limit exercises admission before parsing.
    let mut at_limit = input(Some(MIN_TTL), true, false, MAX_PAYLOAD);
    while at_limit.payload.split_once(':').unwrap().1.len() % 4 == 1 { at_limit.payload.pop(); }
    let n = accept(at_limit, 42, true, false).unwrap();
    assert!(readable(&n, 42 + MIN_TTL * 1000 - 1, false));
    assert!(expired(&n, 42 + MIN_TTL * 1000));
    assert!(!readable(&n, 42 + MIN_TTL * 1000, true));
    assert!(matches!(accept(input(Some(MIN_TTL), true, false, MAX_PAYLOAD + 1), 42, true, false), Err(Rejection::TooLarge)));
}

#[test]
fn authentication_and_no_expiry_are_independent() {
    assert!(matches!(accept(input(Some(MIN_TTL), true, true, 39), 0, false, false), Err(Rejection::Auth)));
    let n = accept(input(Some(MAX_TTL), false, true, 39), 0, true, false).unwrap();
    assert!(n.delete_after_reading);
    assert!(!readable(&n, 0, false));
    assert!(readable(&n, 0, true));
    assert!(matches!(accept(input(None, true, true, 39), 0, true, false), Err(Rejection::Ttl)));
    assert!(matches!(accept(input(Some(MAX_TTL + 1), true, true, 39), 0, true, false), Err(Rejection::Invalid)));
    assert!(matches!(accept(input(Some(MIN_TTL), true, true, 39), u64::MAX, true, false), Err(Rejection::Invalid)));
}
