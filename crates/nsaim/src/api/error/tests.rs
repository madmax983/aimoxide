use super::*;

#[test]
fn our_own_faults_are_logged_and_not_explained() {
    let json = serde_json::from_str::<u8>("x").unwrap_err();
    for e in [
        ApiError::from(StoreError::Missing),
        ApiError::from(PasswordError::Hash(argon2::password_hash::Error::Version)),
        ApiError::Encode(json),
    ] {
        assert_eq!((e.status(), e.code()), (500, "server_error"));
        assert!(e.to_string().starts_with("Something went wrong"), "{e}");
        assert!(e.details().is_some());
    }
}

#[test]
fn what_passes_by_itself_is_unavailable() {
    for e in [
        ApiError::from(PasswordError::Busy),
        ApiError::from(SignOnError::Closing),
        ApiError::from(SignOnError::Hub(Error::Full)),
    ] {
        assert_eq!((e.status(), e.code()), (503, "unavailable"));
        assert_eq!(e.details(), None);
    }
}
