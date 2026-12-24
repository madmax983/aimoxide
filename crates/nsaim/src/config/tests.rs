use super::*;

fn read(params: &[(&str, &str)]) -> Result<Settings, ConfigError> {
    let mut config = Config::new();
    for (key, value) in params {
        config.put("ns/server/s/module/nsaim", key, value);
    }
    Settings::read(&config, "ns/server/s/module/nsaim", Path::new("/home/aim"))
}

#[test]
fn defaults_are_those_of_the_design() {
    let s = read(&[]).unwrap();
    assert_eq!(s.database, Path::new("/home/aim/aim.db"));
    assert!(!s.secure_cookies);
    assert_eq!(s.client_ip_header, None);
    assert_eq!(s.registration, Registration::Open);
    let bot = s.hub.bot.unwrap();
    assert_eq!(bot.name.as_str(), "SmarterCrab");
    assert!(!bot.profile.as_str().is_empty());
    assert_eq!(s.hub.motd, None);
    assert_eq!((s.hub.max_sessions, s.hub.grace_ms), (2_000, 20_000));
}

#[test]
fn everything_can_be_set() {
    let s = read(&[
        ("database", "/data/x.db"),
        ("securecookies", "1"),
        ("clientipheader", " Fly-Client-IP "),
        ("registration", "invite"),
        ("invitecode", "abc"),
        ("maxsessions", "7"),
        ("botname", ""),
        ("motd", "hi"),
        ("grace", "3"),
    ])
    .unwrap();
    assert_eq!(s.database, Path::new("/data/x.db"));
    assert!(s.secure_cookies);
    assert_eq!(s.client_ip_header.as_deref(), Some("Fly-Client-IP"));
    assert_eq!(s.registration, Registration::Invite("abc".into()));
    assert_eq!(s.registration.as_str(), "invite");
    assert!(s.hub.bot.is_none());
    assert_eq!(s.hub.motd.as_deref(), Some("hi"));
    assert_eq!((s.hub.max_sessions, s.hub.grace_ms), (7, 3_000));
    let s = read(&[("registration", "closed")]).unwrap();
    assert_eq!(s.registration, Registration::Closed);
}

#[test]
fn nonsense_is_refused() {
    for (params, want) in [
        (&[("registration", "invite")][..], "no invitecode"),
        (
            &[("registration", "invite"), ("invitecode", " ")][..],
            "no invitecode",
        ),
        (&[("registration", "opne")][..], "open, invite or closed"),
        (&[("securecookies", "maybe")][..], "securecookies"),
        (&[("maxsessions", "0")][..], "maxsessions"),
        (&[("grace", "20s")][..], "grace"),
        (&[("botname", "7 of 9")][..], "botname"),
    ] {
        let e = read(params).unwrap_err().to_string();
        assert!(e.contains(want), "{e}");
    }
}
