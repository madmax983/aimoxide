use serde_json::{from_value, json, to_value};

use super::*;

#[test]
fn nothing_given_is_the_plain_style_written_in_full() {
    let style: Style = from_value(json!({})).unwrap();
    assert_eq!(style, Style::default());
    assert_eq!(
        to_value(style).unwrap(),
        json!({
            "bold": false, "italic": false, "underline": false,
            "color": null, "background": null, "size": 3, "font": null,
        })
    );
}

#[test]
fn a_full_style_survives_the_round_trip() {
    for font in [
        "Arial",
        "Times New Roman",
        "Courier New",
        "Comic Sans MS",
        "Verdana",
        "Georgia",
    ] {
        let given = json!({
            "bold": true, "italic": true, "underline": true,
            "color": "#ff00aa", "background": "#000000", "size": 7, "font": font,
        });
        let style: Style = from_value(given.clone()).unwrap();
        assert_eq!(to_value(style).unwrap(), given);
        assert_eq!(style.size.get(), 7);
    }
}

#[test]
fn colors_are_written_in_lowercase() {
    let color = Color::parse("#FFaa09").unwrap();
    assert_eq!(
        color,
        Color {
            red: 0xff,
            green: 0xaa,
            blue: 0x09
        }
    );
    assert_eq!(color.to_string(), "#ffaa09");
}

#[test]
fn anything_unknown_is_refused() {
    for bad in [
        json!({"blink": true}),
        json!({"bold": "yes"}),
        json!({"bold": null}),
        json!({"size": 0}),
        json!({"size": 8}),
        json!({"size": 3.5}),
        json!({"size": 259}),
        json!({"font": "Papyrus"}),
        json!({"font": "arial"}),
        json!({"color": "red"}),
        json!({"color": "#fff"}),
        json!({"color": "#+12345"}),
        json!({"color": "#gggggg"}),
        json!({"color": "#ff00aa;"}),
        json!({"background": "url(x)"}),
        json!({"color": 5}),
        json!("bold"),
    ] {
        let given = bad.to_string();
        assert!(from_value::<Style>(bad).is_err(), "{given}");
    }
}
