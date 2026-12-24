use super::*;

#[test]
fn cookies_are_found_by_their_whole_name() {
    for (header, want) in [
        ("aimsid=1", Some("1")),
        ("a=b; aimsid=1; c=d", Some("1")),
        ("a=b;aimsid=1;aimsid=2", Some("1")),
        ("aimsid=", Some("")),
        ("xaimsid=1; aimsid2=1; __Host-aimsid=1", None),
        ("aimsid", None),
        ("", None),
    ] {
        assert_eq!(find_cookie(header, "aimsid"), want, "{header}");
    }
}
