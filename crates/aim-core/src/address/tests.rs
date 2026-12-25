use std::net::Ipv4Addr;

use super::*;

fn ip(text: &str) -> IpAddr {
    text.parse().unwrap()
}

#[test]
fn asking_whether_one_may_register_costs_nothing() {
    let mut limits = AddressLimits::new();
    let address = ip("192.0.2.1");
    for _ in 0..9 {
        limits.may_register(address, 0).unwrap();
    }
    while limits.register(address, 0).is_ok() {}
    assert_eq!(
        limits.may_register(address, 0),
        Err(Error::TooManyRegistrations)
    );
}

#[test]
fn sign_ons_come_ten_at_once_and_then_one_in_six_seconds() {
    let mut limits = AddressLimits::new();
    let address = ip("192.0.2.1");
    for _ in 0..10 {
        limits.sign_on(address, 1_000).unwrap();
    }
    assert_eq!(limits.sign_on(address, 1_000), Err(Error::TooManySignOns));
    assert_eq!(limits.sign_on(address, 6_999), Err(Error::TooManySignOns));
    limits.sign_on(address, 7_000).unwrap();
    limits.sign_on(ip("192.0.2.2"), 7_000).unwrap();
}

#[test]
fn registrations_come_five_at_once_and_then_one_in_ten_minutes() {
    let mut limits = AddressLimits::new();
    let address = ip("192.0.2.1");
    for _ in 0..5 {
        limits.register(address, 0).unwrap();
    }
    assert_eq!(
        limits.register(address, 599_999),
        Err(Error::TooManyRegistrations)
    );
    limits.register(address, 600_000).unwrap();
    limits.sign_on(address, 0).unwrap();
}

#[test]
fn an_ipv6_client_is_a_64() {
    let mut limits = AddressLimits::new();
    for n in 0..5 {
        limits
            .register(ip(&format!("2001:db8:1:2::{n}")), 0)
            .unwrap();
    }
    assert!(limits.register(ip("2001:db8:1:2:ffff::1"), 0).is_err());
    limits.register(ip("2001:db8:1:3::1"), 0).unwrap();
}

#[test]
fn a_mapped_ipv4_address_is_that_ipv4_address() {
    let mut limits = AddressLimits::new();
    for _ in 0..5 {
        limits.register(ip("::ffff:192.0.2.1"), 0).unwrap();
    }
    assert!(limits.register(ip("192.0.2.1"), 0).is_err());
    limits.register(ip("::ffff:192.0.2.2"), 0).unwrap();
}

#[test]
fn only_addresses_with_a_full_burst_are_forgotten() {
    let mut limits = AddressLimits::new();
    limits.sign_on(ip("192.0.2.1"), 0).unwrap();
    limits.register(ip("192.0.2.1"), 0).unwrap();
    limits.prune(5_999);
    assert_eq!(
        (limits.sign_ons.0.len(), limits.registrations.0.len()),
        (1, 1)
    );
    limits.prune(6_000);
    assert_eq!(
        (limits.sign_ons.0.len(), limits.registrations.0.len()),
        (0, 1)
    );
    limits.prune(600_000);
    assert!(limits.registrations.0.is_empty());
}

#[test]
fn a_flood_of_addresses_does_not_fill_the_memory() {
    let mut limits = AddressLimits::new();
    let many = u32::try_from(MAX_ADDRESSES).unwrap() + 1_000;
    for n in 0..many {
        limits.register(Ipv4Addr::from_bits(n).into(), 0).unwrap();
    }
    assert_eq!(limits.registrations.0.len(), MAX_ADDRESSES);
    // Someone who is remembered is not mistaken for a new address.
    let known = *limits.registrations.0.keys().next().unwrap();
    for _ in 0..4 {
        limits.register(known, 0).unwrap();
    }
    assert!(limits.register(known, 0).is_err());
}
