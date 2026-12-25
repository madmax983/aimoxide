use super::*;

/// A letter of more than one byte, to tell characters from bytes.
fn wide(count: usize) -> String {
    "\u{e9}".repeat(count)
}

#[test]
fn lengths_are_counted_in_characters() {
    let too_long = |field, max| Err(Invalid::TooLong { field, max });
    assert!(ImText::parse(&wide(2000)).is_ok());
    assert_eq!(
        ImText::parse(&wide(2001)).map(drop),
        too_long(Field::Message, 2000)
    );
    assert!(AwayText::parse(&wide(1024)).is_ok());
    assert_eq!(
        AwayText::parse(&wide(1025)).map(drop),
        too_long(Field::AwayMessage, 1024)
    );
    assert!(Profile::parse(&wide(1024)).is_ok());
    assert_eq!(
        Profile::parse(&wide(1025)).map(drop),
        too_long(Field::Profile, 1024)
    );
    assert!(GroupName::parse(&wide(32)).is_ok());
    assert_eq!(
        GroupName::parse(&wide(33)).map(drop),
        too_long(Field::GroupName, 32)
    );
    assert!(check_password(&wide(128)).is_ok());
    assert_eq!(check_password(&wide(129)), too_long(Field::Password, 128));
    assert!(check_password(&wide(8)).is_ok());
    assert_eq!(
        check_password(&wide(7)),
        Err(Invalid::TooShort {
            field: Field::Password,
            min: 8
        })
    );
}

#[test]
fn blank_texts_are_empty_except_a_profile() {
    for blank in ["", " ", "\n\t ", "\u{a0}\u{3000}"] {
        assert_eq!(ImText::parse(blank), Err(Invalid::Empty(Field::Message)));
        assert_eq!(
            AwayText::parse(blank),
            Err(Invalid::Empty(Field::AwayMessage))
        );
        assert_eq!(
            GroupName::parse(blank),
            Err(Invalid::Empty(Field::GroupName))
        );
        assert_eq!(Profile::parse(blank).unwrap().as_str(), blank);
    }
    assert_eq!(Profile::default(), Profile::parse("").unwrap());
}

#[test]
fn control_characters_are_refused_except_newline_and_tab() {
    for c in ['\0', '\r', '\u{1b}', '\u{7f}', '\u{85}'] {
        let text = format!("a long enough {c} text");
        assert_eq!(
            ImText::parse(&text),
            Err(Invalid::Character(Field::Message))
        );
        assert_eq!(
            AwayText::parse(&text),
            Err(Invalid::Character(Field::AwayMessage))
        );
        assert_eq!(
            Profile::parse(&text),
            Err(Invalid::Character(Field::Profile))
        );
        assert_eq!(
            GroupName::parse(&text),
            Err(Invalid::Character(Field::GroupName))
        );
        assert_eq!(
            check_password(&text),
            Err(Invalid::Character(Field::Password))
        );
    }
    let text = "two\nlines\tand a tab";
    assert_eq!(ImText::parse(text).unwrap().as_str(), text);
    assert!(AwayText::parse(text).is_ok());
    assert!(Profile::parse(text).is_ok());
    assert_eq!(
        GroupName::parse("two\nlines"),
        Err(Invalid::Character(Field::GroupName))
    );
}

#[test]
fn message_text_is_not_in_debug_output() {
    let text = ImText::parse("a secret").unwrap();
    assert_eq!(format!("{text:?}"), "ImText(8 bytes)");
}

#[test]
fn script_text_is_clipped_instead_of_refused() {
    assert_eq!(
        ImText::clipped("bell\u{7} rings\r\n").unwrap().as_str(),
        "bell rings\n"
    );
    assert_eq!(ImText::clipped(&wide(3000)).unwrap().as_str(), wide(2000));
    assert_eq!(ImText::clipped(" \r\u{7}"), None);
}

#[test]
fn messages_are_sentences_about_the_text() {
    let error = |r: Result<GroupName, Invalid>| r.unwrap_err().to_string();
    assert_eq!(error(GroupName::parse("")), "Your group name is empty.");
    assert_eq!(
        error(GroupName::parse(&wide(33))),
        "Your group name is too long. The limit is 32 characters."
    );
    assert_eq!(
        AwayText::parse("\0").unwrap_err().to_string(),
        "Your away message contains a character that is not allowed."
    );
    assert_eq!(
        Profile::parse(&wide(1025)).unwrap_err().to_string(),
        "Your profile is too long. The limit is 1024 characters."
    );
    assert_eq!(
        ImText::parse("").unwrap_err().to_string(),
        "Your message is empty."
    );
    assert_eq!(
        check_password("short").unwrap_err().to_string(),
        "Your password is too short. It needs at least 8 characters."
    );
    assert_eq!(
        GroupName::parse("Co-Workers").unwrap().to_string(),
        "Co-Workers"
    );
}
