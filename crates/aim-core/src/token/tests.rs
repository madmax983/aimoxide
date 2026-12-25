use super::*;

#[test]
fn hex_round_trips() {
    let bytes: [u8; 32] = std::array::from_fn(|n| u8::try_from(n * 8 + 7).unwrap());
    let token = SessionToken::new(bytes);
    let hex = token.to_hex();
    assert_eq!(hex.len(), 64);
    assert!(hex.starts_with("070f171f"));
    assert_eq!(SessionToken::from_hex(&hex), Some(token));
}

#[test]
fn other_text_is_no_token() {
    let hex = SessionToken::new([0xab; 32]).to_hex();
    for bad in [
        "",
        &hex[1..],
        &format!("{hex}0"),
        &hex.to_uppercase(),
        &hex.replace('a', "g"),
    ] {
        assert_eq!(SessionToken::from_hex(bad), None, "{bad}");
    }
}

#[test]
fn debug_output_keeps_the_secret() {
    assert_eq!(
        format!("{:?}", SessionToken::new([7; 32])),
        "SessionToken(..)"
    );
}
