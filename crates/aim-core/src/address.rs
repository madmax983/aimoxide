//! Limits on what one client address can ask for before anyone is signed on.

use std::collections::HashMap;
use std::net::{IpAddr, Ipv6Addr};

use aim_rules::bucket::{Bucket, Rate};

use crate::error::Error;
use crate::limits::{REGISTRATION_RATE, SIGN_ON_RATE};

/// The most addresses remembered per limit, some megabytes of them.
const MAX_ADDRESSES: usize = 50_000;

/// Rate limits per client address.  Separate from the [`Hub`](crate::Hub), so
/// that a password check does not wait for its lock.
#[derive(Debug, Default)]
pub struct AddressLimits {
    sign_ons: Buckets,
    registrations: Buckets,
}

impl AddressLimits {
    /// No address has asked for anything yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// Counts one sign-on attempt.
    pub fn sign_on(&mut self, address: IpAddr, now_ms: u64) -> Result<(), Error> {
        if self.sign_ons.take(address, now_ms, SIGN_ON_RATE) {
            Ok(())
        } else {
            Err(Error::TooManySignOns)
        }
    }

    /// Whether [`register`](Self::register) would be granted now.
    pub fn may_register(&self, address: IpAddr, now_ms: u64) -> Result<(), Error> {
        let bucket = self.registrations.0.get(&client(address)).copied();
        if bucket.is_none_or(|mut bucket| bucket.try_take(now_ms, REGISTRATION_RATE)) {
            Ok(())
        } else {
            Err(Error::TooManyRegistrations)
        }
    }

    /// Counts one registration attempt.
    pub fn register(&mut self, address: IpAddr, now_ms: u64) -> Result<(), Error> {
        if self.registrations.take(address, now_ms, REGISTRATION_RATE) {
            Ok(())
        } else {
            Err(Error::TooManyRegistrations)
        }
    }

    /// Forgets the addresses that have their whole burst back.  Call it now
    /// and then; it changes no decision.
    pub fn prune(&mut self, now_ms: u64) {
        self.sign_ons.prune(now_ms, SIGN_ON_RATE);
        self.registrations.prune(now_ms, REGISTRATION_RATE);
    }
}

#[derive(Debug, Default)]
struct Buckets(HashMap<IpAddr, Bucket>);

impl Buckets {
    fn take(&mut self, address: IpAddr, now_ms: u64, rate: Rate) -> bool {
        let client = client(address);
        if self.0.len() >= MAX_ADDRESSES && !self.0.contains_key(&client) {
            // Forgetting someone at random is the lesser evil: turning new
            // addresses away would let whoever has this many lock everyone
            // out, and they gain little from being forgotten.
            if let Some(victim) = self.0.keys().next().copied() {
                self.0.remove(&victim);
            }
        }
        self.0
            .entry(client)
            .or_insert_with(|| Bucket::new(now_ms, rate))
            .try_take(now_ms, rate)
    }

    fn prune(&mut self, now_ms: u64, rate: Rate) {
        self.0.retain(|_, bucket| !bucket.is_full(now_ms, rate));
    }
}

/// The part of an address that stands for one client: an IPv6 subscriber has
/// a whole /64 to pick addresses from.
fn client(address: IpAddr) -> IpAddr {
    match address.to_canonical() {
        IpAddr::V6(v6) => IpAddr::V6(Ipv6Addr::from_bits(v6.to_bits() & !u128::from(u64::MAX))),
        v4 @ IpAddr::V4(_) => v4,
    }
}

#[cfg(test)]
mod tests;
