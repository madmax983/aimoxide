//! Integration tests: the module in a live server, over real sockets.

#![allow(clippy::unwrap_used, reason = "this is all test code")]

mod accounts;
mod admin;
mod bot;
mod client;
mod headers;
mod lists;
mod races;
mod refusals;
mod server;
mod streams;
mod talk;
