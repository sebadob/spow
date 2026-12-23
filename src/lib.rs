// Copyright 2025 Sebastian Dobe <sebastiandobe@mailbox.org>

#![doc = include_str!("../README.md")]

#[cfg(feature = "server")]
pub mod pow;
#[cfg(feature = "client")]
pub mod wasm;
#[cfg(any(feature = "server", feature = "client"))]
mod work;
