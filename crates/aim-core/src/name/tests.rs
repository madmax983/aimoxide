use super::*;

fn key(name: &str) -> String {
    ScreenName::parse(name).unwrap().key().to_string()
}

#[test]
fn keeps_the_spelling_and_derives_the_key() {
    let name = ScreenName::parse("Sk8er Boi").unwrap();
    assert_eq!(name.as_str(), "Sk8er Boi");
    assert_eq!(name.to_string(), "Sk8er Boi");
    assert_eq!(name.key().as_str(), "sk8erboi");
    assert_eq!(serde_json::to_string(&name).unwrap(), r#""Sk8er Boi""#);
}

#[test]
fn names_with_the_same_key_are_the_same_person_but_not_the_same_spelling() {
    let (a, b) = (
        ScreenName::parse("Sk8er Boi").unwrap(),
        ScreenName::parse("sk8erboi").unwrap(),
    );
    assert_eq!(a.key(), b.key());
    assert_ne!(a, b);
}

#[test]
fn accepts_the_limits() {
    assert_eq!(key("abc"), "abc");
    assert_eq!(key("a b c d"), "abcd");
    assert_eq!(key("A234567890123456"), "a234567890123456");
}

#[test]
fn rejects_what_the_rules_reject() {
    for (name, why) in [
        ("", Invalid::NameLength),
        ("ab", Invalid::NameLength),
        ("a2345678901234567", Invalid::NameLength),
        ("4ever", Invalid::NameStart),
        (" abc", Invalid::NameStart),
        ("abc ", Invalid::NameSpaces),
        ("ab  cd", Invalid::NameSpaces),
        ("a b", Invalid::NameKeyLength),
        ("under_score", Invalid::NameCharacter),
        ("tab\tbed", Invalid::NameCharacter),
        ("caf\u{e9}", Invalid::NameCharacter),
        ("\u{430}dmin", Invalid::NameCharacter),
    ] {
        assert_eq!(ScreenName::parse(name), Err(why), "{name:?}");
    }
}

#[test]
fn staff_and_the_bot_are_reserved_however_they_are_spelled() {
    let reserved = |name: &str, bot: Option<&ScreenName>| {
        is_reserved(ScreenName::parse(name).unwrap().key(), bot)
    };
    let bot = ScreenName::parse("Hal Nine").unwrap();
    assert!(reserved("Ad Min", None));
    assert!(reserved("AIMoxide", None));
    assert!(!reserved("halnine", None));
    assert!(reserved("halnine", Some(&bot)));
    assert!(!reserved("Sk8er Boi", Some(&bot)));
}
