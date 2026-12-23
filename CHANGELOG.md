# Changelog

## v0.8.2

Fixes a bug where the WASM client could not solve the new v2 challenges.

## v0.8.1

Adds additional `is_ascii()` checks for validation and work functions to prevent a possible `panic`
on forged input from an attacker. This was necessary, because parsers to byte-offset slicing.

## v0.8.0

New v2 challenges improve the p99 of solving. They chain four solve rounds, each with a difficulty
two levels below the stored effective difficulty, so the total work stays the same as v1 at the same
difficulty value. Four short searches have a much lighter tail than one long search, which lowers
the worst case solve time noticeably. Verification stays `O(1)`.

`Pow::new()` and `Pow::with_difficulty()` now create v2 challenges, so v2 is always the default.
`Pow::with_difficulty_v1()` can be used to create the old versions.

New `Pow::with_difficulty_and_secret()` builds a v2 challenge signed with a given secret string
instead of the statically initialized one. The matching `Pow::validate_with_secret()` validates
such challenges against the same given secret.

## v0.7.0

- Dependencies were bumped.
- The `asm` feature was removed. It does not exist anymore for the new `sha2` version.
- The MSRV has been bumped to `1.85.1`.

## v0.6.0

The function signature for `pow_work_wasm` on the client has been changed and is sync now. The main
idea why it was async before was, that I wanted to push the calculations to a web worker and
retrieve the result async. However, after doing this in some of my projects now, it is a lot easier
and more straight forward to do it with a tiny bit of Javascript boilerplate. This also keeps the
wasm size a bit smaller.

This is kind of a breaking change, but at the same time it's not. The currently existing `await` in
any JS code will just be a noop. However, to have a clean code, you should remove it from this
version on.

## v0.5.0

This version just bumps internal dependencies.

## v0.4.0

### Breaking

There are now `server` and `client` features that must be enabled properly.  
The old behavior was to simply separate code by target arch. However, this prevented you from
compiling the server side logic as WASM, which you might want to do in certain cases.

The output directory has changed to `prebuilt/`, because you will now also find prebuilt server side
WASM that can't only solve a challenge, but also create a new one and validate. This makes it
possible to host the server side not only from a Rust backend, but basically anything that can work
with WASM in the backend like NodeJS.

## v0.3.0

- The `asm` feature has been made opt-it, because it is problematic on Windows
- rebuild the wasm binary with latest updates and wasm-bindgen

## v0.2.0

- Changed the default difficulty to `20`, which is more reasonable for modern processors
- Added `Pow::init_bytes()` to init the secrets from given bytes

## v0.1.1

Include more documentation on docs.rs

## v0.1.0

Open Source Release
