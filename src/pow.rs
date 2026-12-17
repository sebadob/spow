use base64::Engine as _;
use base64::engine::general_purpose::STANDARD_NO_PAD;
use jiff::{SignedDuration, Timestamp};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fmt::Display;
use std::num::ParseIntError;
use std::sync::OnceLock;
use thiserror::Error;

// 12 bytes plain
const SALT_LEN_B64: usize = 16;
const CHALLENGE_LEN_B64: usize = 43;

// shortest possible string:
// 1:20:1702682422:Rhs5wflYb9mpiDQX:F+CSBSpalGG6FvfSUYjN8zw95z/LYd7jnnu+lYhA3wI:0
const MIN_LEN_VERIFY: usize = 1 + 1 + 2 + 1 + 10 + 1 + SALT_LEN_B64 + 1 + CHALLENGE_LEN_B64 + 1 + 1;

// v2 chains `V2_ROUNDS` solve rounds. Each round appends its solution, separated by `:`, which is
// therefore reserved and must not appear inside a single solution.
const V2_ROUNDS: u8 = 4;
// Per-round difficulty offset for v2, equal to log2(V2_ROUNDS). Subtracting it keeps the total
// work at V2_ROUNDS * 2^(difficulty - offset), which matches the single-search work of v1 at the
// same difficulty value.
const V2_ROUND_DIFFICULTY_OFFSET: u8 = 2;
// shortest possible v2 string (four single-digit solutions `0:0:0:0`):
// 2:20:1702682422:Rhs5wflYb9mpiDQX:F+CSBSpalGG6FvfSUYjN8zw95z/LYd7jnnu+lYhA3wI:0:0:0:0
const MIN_LEN_VERIFY_V2: usize =
    1 + 1 + 2 + 1 + 10 + 1 + SALT_LEN_B64 + 1 + CHALLENGE_LEN_B64 + 1 + 7;

const DEFAULT_DIFFICULTY: u8 = 20;

static SECRET: OnceLock<String> = OnceLock::new();

#[derive(Debug, Error)]
pub enum PowError {
    #[error("Pow::init() must be called once before using it")]
    Init,
    #[error("{0}")]
    Difficulty(&'static str),
    #[error("Cannot generate a secure random value")]
    Randomize,
    #[error("Verification failed: {0}")]
    Verify(&'static str),
}

impl From<ParseIntError> for PowError {
    fn from(_: ParseIntError) -> Self {
        Self::Verify("Cannot parse the input")
    }
}

/// A Proof of Work which is compute-heavy to solve.
///
/// A higher difficulty will increase the calculation time for solving the Proof of Work to grow
/// exponentially. The validation on the server side will always be `O(1)`, no matter how high the
/// difficulty has been set.
///
/// The `PoW` itself is a modified version of the very popular Hashcat algorithm.
///
/// You must call either `Pow::init()` or `Pow::init_random()` once at application startup.
#[derive(Debug, Serialize, Deserialize)]
pub struct Pow {
    pub version: u8,
    pub difficulty: u8,
    pub salt: String,
    pub challenge: String,
    pub expires: i64,
}

impl Display for Pow {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}:{}:{}:{}:{}:",
            self.version, self.difficulty, self.expires, self.salt, self.challenge
        )
    }
}

impl Pow {
    /// Build the challenge for the client from this `PoW`. This will lead to the same result as
    /// just calling `.to_string()` on a `PoW`. You can use either one.
    #[must_use]
    pub fn build_challenge(&self) -> String {
        self.to_string()
    }

    /// Static initializer for the secret used on the server-side. This must be called once at
    /// application start up before you can create any `PoW`'s.
    pub fn init(secret: String) {
        let _ = SECRET.set(secret);
    }

    /// The same as `init()`, but initializes a given secret in bytes format
    pub fn init_bytes(secret: &[u8]) {
        let _ = SECRET.set(STANDARD_NO_PAD.encode(secret));
    }

    /// The same as `init()`, but initializes a random secret each time.
    pub fn init_random() -> Result<(), PowError> {
        let mut buf = [0u8; 24];
        getrandom::fill(&mut buf).map_err(|_| PowError::Randomize)?;
        let _ = SECRET.set(STANDARD_NO_PAD.encode(buf));
        Ok(())
    }

    #[inline]
    fn get_secret() -> Result<&'static String, PowError> {
        SECRET.get().ok_or(PowError::Init)
    }

    /// Create a new v2 `PoW` which will be valid for the given amount of seconds.
    ///
    /// Choose a validity as short as possible and as long as needed to prevent `PoW` re-use without
    /// the need for a local cache with recently used `PoW`'s.
    ///
    /// The default difficulty of `20` will be chosen, which is reasonable if you use the wasm
    /// client in the browser. If you however must use JS, which you should only do for a very good
    /// reason, you need a way lower difficulty to not harm the UX.
    pub fn new(valid_seconds: u32) -> Result<Self, PowError> {
        Self::build(2, DEFAULT_DIFFICULTY, valid_seconds, Self::get_secret()?)
    }

    /// Create a new v2 `PoW` with a custom difficulty.
    ///
    /// v2 chains `V2_ROUNDS` solve rounds. The stored difficulty is the effective difficulty, and
    /// every round derives a lower per-round difficulty so the total work stays close to v1 at the
    /// same difficulty value.
    pub fn with_difficulty(difficulty: u8, valid_seconds: u32) -> Result<Self, PowError> {
        Self::validate_difficulty(difficulty)?;
        Self::build(2, difficulty, valid_seconds, Self::get_secret()?)
    }

    /// Create a new v1 `PoW` with a custom difficulty.
    ///
    /// v1 is the legacy single-round format. The default builders create v2 challenges, which have
    /// a much lighter solve time tail at the same total work.
    pub fn with_difficulty_v1(difficulty: u8, valid_seconds: u32) -> Result<Self, PowError> {
        Self::validate_difficulty(difficulty)?;
        Self::build(1, difficulty, valid_seconds, Self::get_secret()?)
    }

    /// Same as `with_difficulty()`, but signs the challenge with the given secret instead of the
    /// statically initialized one.
    ///
    /// Use `validate_with_secret()` with the same secret to validate the solved result.
    pub fn with_difficulty_and_secret(
        difficulty: u8,
        valid_seconds: u32,
        secret: &str,
    ) -> Result<Self, PowError> {
        Self::validate_difficulty(difficulty)?;
        Self::build(2, difficulty, valid_seconds, secret)
    }

    fn build(
        version: u8,
        difficulty: u8,
        valid_seconds: u32,
        secret: &str,
    ) -> Result<Self, PowError> {
        let salt = Self::salt()?;
        let expires =
            (Timestamp::now() + SignedDuration::from_secs(i64::from(valid_seconds))).as_second();
        let challenge = Self::challenge(version, difficulty, expires, &salt, secret);

        Ok(Self {
            version,
            difficulty,
            salt,
            challenge,
            expires,
        })
    }

    #[inline]
    fn salt() -> Result<String, PowError> {
        let mut buf = [0u8; 12];
        getrandom::fill(&mut buf).map_err(|_| PowError::Randomize)?;
        Ok(STANDARD_NO_PAD.encode(buf))
    }

    #[inline]
    fn challenge(version: u8, difficulty: u8, expires: i64, salt: &str, secret: &str) -> String {
        let plain = format!("{version}{difficulty}{expires}{salt}{secret}");
        let hash = Sha256::digest(plain.as_bytes());
        STANDARD_NO_PAD.encode(hash.as_slice())
    }

    #[inline]
    fn challenge_verify(
        version: u8,
        difficulty: u8,
        expires: i64,
        salt: &str,
        challenge: &str,
        secret: &str,
    ) -> Result<(), PowError> {
        let b64 = Self::challenge(version, difficulty, expires, salt, secret);
        if challenge == b64.as_str() {
            Ok(())
        } else {
            Err(PowError::Verify("Challenge cannot be verified"))
        }
    }

    /// Solve the given challenge.
    pub fn work(input: &str) -> Result<String, PowError> {
        // Fixed-offset slicing just like validate(), so non-ASCII input is rejected up front.
        if !input.is_ascii() {
            return Err(PowError::Verify("Input must be ASCII"));
        }

        if input.len() < 2 {
            return Err(PowError::Verify("Invalid input length"));
        }

        match &input[..1] {
            "1" => Self::work_v1(input),
            "2" => Self::work_v2(input),
            _ => Err(PowError::Verify("Unknown version")),
        }
    }

    fn work_v1(input: &str) -> Result<String, PowError> {
        use std::fmt::Write;

        let difficulty = input[2..4].parse::<u8>()?;
        let mut counter: u64 = 0;
        let mut buf = String::with_capacity(8);

        loop {
            write!(buf, "{}", counter).unwrap();
            let hash = Sha256::new()
                .chain_update(input.as_bytes())
                .chain_update(buf.as_bytes())
                .finalize();

            if Self::has_leading_zeros(hash.as_slice(), difficulty) {
                return Ok(format!("{}{}", input, counter));
            }

            counter += 1;
            buf.clear();
        }
    }

    fn work_v2(input: &str) -> Result<String, PowError> {
        use std::fmt::Write;

        let difficulty = input[2..4].parse::<u8>()?;
        let round_difficulty = Self::round_difficulty(difficulty)?;

        // `input` is the challenge and ends with `:`, so the first solution is appended directly
        // and each further round is separated by another `:`.
        let mut solved = input.to_string();
        for round in 0..V2_ROUNDS {
            let mut counter: u64 = 0;
            let mut buf = String::with_capacity(8);

            loop {
                write!(buf, "{}", counter).unwrap();
                let hash = Sha256::new()
                    .chain_update(solved.as_bytes())
                    .chain_update(buf.as_bytes())
                    .finalize();

                if Self::has_leading_zeros(hash.as_slice(), round_difficulty) {
                    solved.push_str(&counter.to_string());
                    break;
                }

                counter += 1;
                buf.clear();
            }

            if round < V2_ROUNDS - 1 {
                solved.push(':');
            }
        }

        Ok(solved)
    }

    /// Returns `true` when the first `count` bits of `input` are all zero.
    #[doc(hidden)]
    #[must_use]
    #[inline]
    pub fn has_leading_zeros(input: &[u8], count: u8) -> bool {
        let target = u32::from(count);
        let mut zeros = 0u32;
        let mut pos = 0;
        for chunk in input.chunks_exact(8) {
            let word = u64::from_be_bytes(chunk.try_into().unwrap());
            pos += 8;
            if word != 0 {
                // The first non-zero word fixes the total, scanning on cannot change it.
                return zeros + word.leading_zeros() >= target;
            }
            zeros += 64;
            if zeros >= target {
                return true;
            }
        }
        for &byte in &input[pos..] {
            if byte != 0 {
                return zeros + byte.leading_zeros() >= target;
            }
            zeros += 8;
            if zeros >= target {
                return true;
            }
        }
        false
    }

    /// Validate a solved `PoW`
    ///
    /// It will return the challenge after successful validation, which could be used do implement
    /// re-use mechanisms or something like that.
    pub fn validate(input: &str) -> Result<&str, PowError> {
        Self::validate_with(input, Self::get_secret()?)
    }

    /// Same as `validate()`, but verifies against the given secret instead of the statically
    /// initialized one, matching `with_difficulty_and_secret()`.
    pub fn validate_with_secret<'a>(input: &'a str, secret: &str) -> Result<&'a str, PowError> {
        Self::validate_with(input, secret)
    }

    fn validate_with<'a>(input: &'a str, secret: &str) -> Result<&'a str, PowError> {
        // All downstream parsing slices at fixed byte offsets, which panics on char boundaries
        // when a multibyte char straddles one. A solved PoW is pure ASCII, so reject anything
        // else before any slicing happens. Control bytes pass this gate, but they cannot panic
        // either: every later operation is total or returns Err, so they fail verification.
        if !input.is_ascii() {
            return Err(PowError::Verify("Input must be ASCII"));
        }

        if input.len() < 2 {
            return Err(PowError::Verify("Invalid input length"));
        }

        match input[..1].parse::<u8>()? {
            1 => Self::validate_v1(input, secret),
            2 => Self::validate_v2(input, secret),
            _ => Err(PowError::Verify("Invalid version")),
        }
    }

    fn validate_v1<'a>(input: &'a str, secret: &str) -> Result<&'a str, PowError> {
        if input.len() < MIN_LEN_VERIFY {
            return Err(PowError::Verify("Invalid input length"));
        }

        // example input:
        // 1:20:1702684559:OyYuEP70pUiTa3NK:KLk3tEG+Kn79ROObaRMLptwWzYs4OFSfm0FACdAgQ9g:79715

        let difficulty = input[2..4].parse::<u8>()?;
        if Self::validate_difficulty(difficulty).is_err() {
            return Err(PowError::Verify("Invalid difficulty"));
        }

        let expires = input[5..15].parse::<i64>()?;
        let now = Timestamp::now().as_second();
        if now > expires {
            return Err(PowError::Verify("Pow has expired"));
        }

        let salt_end = 16 + SALT_LEN_B64;
        let salt = &input[16..salt_end];
        let end_challenge = salt_end + CHALLENGE_LEN_B64 + 1;
        let challenge = &input[(salt_end + 1)..end_challenge];

        Self::challenge_verify(1, difficulty, expires, salt, challenge, secret)?;

        let counter = &input[(end_challenge + 1)..];
        if counter.is_empty() {
            return Err(PowError::Verify("Counter too short"));
        }

        // finally, verify the leading zero's
        let hash = Sha256::digest(input.as_bytes());
        let bytes = hash.as_slice();
        if Self::has_leading_zeros(bytes, difficulty) {
            Ok(challenge)
        } else {
            Err(PowError::Verify("Invalid PoW"))
        }
    }

    fn validate_v2<'a>(input: &'a str, secret: &str) -> Result<&'a str, PowError> {
        if input.len() < MIN_LEN_VERIFY_V2 {
            return Err(PowError::Verify("Invalid input length"));
        }

        // example input:
        // 2:20:1702684559:OyYuEP70pUiTa3NK:KLk3tEG+Kn79ROObaRMLptwWzYs4OFSfm0FACdAgQ9g:12:34:56:
        // 78

        let difficulty = input[2..4].parse::<u8>()?;
        if Self::validate_difficulty(difficulty).is_err() {
            return Err(PowError::Verify("Invalid difficulty"));
        }

        let expires = input[5..15].parse::<i64>()?;
        let now = Timestamp::now().as_second();
        if now > expires {
            return Err(PowError::Verify("Pow has expired"));
        }

        let salt_end = 16 + SALT_LEN_B64;
        let salt = &input[16..salt_end];
        let end_challenge = salt_end + CHALLENGE_LEN_B64 + 1;
        let challenge = &input[(salt_end + 1)..end_challenge];

        Self::challenge_verify(2, difficulty, expires, salt, challenge, secret)?;

        let round_difficulty = Self::round_difficulty(difficulty)?;

        // verify every chained round by hashing the prefix that ends at that round's solution
        let solutions = &input[(end_challenge + 1)..];
        let mut pos = end_challenge + 1;
        let mut seen = 0u8;
        for solution in solutions.split(':') {
            if solution.is_empty() {
                return Err(PowError::Verify("Empty solution"));
            }
            seen += 1;
            if seen > V2_ROUNDS {
                return Err(PowError::Verify("Too many solutions"));
            }

            pos += solution.len();
            let hash = Sha256::digest(&input.as_bytes()[..pos]);
            if !Self::has_leading_zeros(hash.as_slice(), round_difficulty) {
                return Err(PowError::Verify("Invalid PoW"));
            }
            pos += 1;
        }

        if seen != V2_ROUNDS {
            return Err(PowError::Verify("Too few solutions"));
        }

        Ok(challenge)
    }

    #[inline]
    fn validate_difficulty(difficulty: u8) -> Result<(), PowError> {
        if (10u8..99).contains(&difficulty) {
            Ok(())
        } else {
            Err(PowError::Difficulty("Difficulty must be between 10 and 99"))
        }
    }

    /// Derive the per-round difficulty for v2 from the effective difficulty.
    ///
    /// Each of the `V2_ROUNDS` searches needs `2^round_difficulty` trials, so subtracting
    /// `V2_ROUND_DIFFICULTY_OFFSET` keeps the total work close to the single-search work of v1 at
    /// the same difficulty value.
    #[inline]
    fn round_difficulty(difficulty: u8) -> Result<u8, PowError> {
        difficulty
            .checked_sub(V2_ROUND_DIFFICULTY_OFFSET)
            .ok_or(PowError::Verify("Difficulty too low for the round count"))
    }
}

#[cfg(test)]
mod tests {
    use crate::pow::{MIN_LEN_VERIFY, Pow};
    use jiff::Timestamp;

    const SECRET: &str = "MySecureTestSecret1337";

    #[test]
    fn test_challenge_verify() {
        Pow::init(SECRET.to_string());
        let ts = Timestamp::now().as_second();
        let salt = Pow::salt().unwrap();
        let challenge = Pow::challenge(1, 20, ts, &salt, SECRET);
        assert!(Pow::challenge_verify(1, 20, ts, &salt, &challenge, SECRET).is_ok());
    }

    #[test]
    fn test_hash() {
        // for _ in 0..20 {
        Pow::init(SECRET.to_string());
        let pow = Pow::new(60).unwrap();

        let pow_challenge = pow.to_string();
        println!("challenge:\n{}", pow_challenge);

        // work and find a matching counter
        let res = Pow::work(&pow_challenge).unwrap();
        println!("res:\n{}", res);
        assert!(res.len() > MIN_LEN_VERIFY);

        // verify the result
        assert!(Pow::validate(&res).is_ok());
    }

    #[test]
    fn test_hash_v2() {
        Pow::init(SECRET.to_string());
        let pow = Pow::with_difficulty(12, 60).unwrap();

        let pow_challenge = pow.to_string();
        // work and find the chained solutions
        let res = Pow::work(&pow_challenge).unwrap();

        // verify the result and that it carries the effective difficulty
        assert!(res.starts_with("2:12:"));
        assert!(Pow::validate(&res).is_ok());
        assert_eq!(pow_challenge, format!("{pow}"));
    }

    #[test]
    fn test_hash_v1() {
        Pow::init(SECRET.to_string());
        let pow = Pow::with_difficulty_v1(12, 60).unwrap();

        let pow_challenge = pow.to_string();
        let res = Pow::work(&pow_challenge).unwrap();

        // the solved result still carries the effective difficulty of the v1 challenge
        assert!(res.starts_with("1:12:"));
        assert!(Pow::validate(&res).is_ok());
    }

    #[test]
    fn test_hash_custom_secret() {
        Pow::init(SECRET.to_string());
        let pow = Pow::with_difficulty_and_secret(12, 60, "custom-secret").unwrap();

        let pow_challenge = pow.to_string();
        let res = Pow::work(&pow_challenge).unwrap();

        // the given secret validates the result, the static one cannot
        assert!(Pow::validate_with_secret(&res, "custom-secret").is_ok());
        assert!(Pow::validate(&res).is_err());
    }

    #[test]
    fn test_has_leading_zeros() {
        // The byte-at-a-time loop that the chunked version must agree with on every input shape.
        fn reference(input: &[u8], count: u8) -> bool {
            let target = u32::from(count);
            let mut zeros = 0u32;
            for &byte in input {
                zeros += byte.leading_zeros();
                if zeros >= target {
                    return true;
                }
                if byte != 0 {
                    return false;
                }
            }
            false
        }

        for len in 0..=40usize {
            for count in 0..=99u8 {
                let mut input = vec![0u8; len];
                assert_eq!(
                    Pow::has_leading_zeros(&input, count),
                    reference(&input, count),
                    "all zeros, len={len} count={count}"
                );
                for pos in 0..len {
                    input[pos] = 0x80;
                    assert_eq!(
                        Pow::has_leading_zeros(&input, count),
                        reference(&input, count),
                        "len={len} count={count} pos={pos}"
                    );
                    input[pos] = 0;
                }
            }
        }
    }

    #[test]
    fn test_non_ascii_input_is_rejected_without_panicking() {
        Pow::init(SECRET.to_string());

        // The reported shape: exactly 78 bytes, starting with a multibyte char.
        let input = format!("{}{}", '\u{3042}', "a".repeat(75));
        assert_eq!(input.len(), 78);
        assert!(Pow::validate(&input).is_err());
        assert!(Pow::validate_with_secret(&input, SECRET).is_err());

        // A multibyte char straddling the difficulty slice, behind a valid version digit.
        for pos in [1usize, 3] {
            let mut bytes = format!("1{}", "a".repeat(77)).into_bytes();
            bytes[pos..pos + 3].copy_from_slice(b"\xe3\x81\x82");
            let input = String::from_utf8(bytes).unwrap();
            assert!(
                Pow::validate(&input).is_err(),
                "multibyte char at byte {pos}"
            );
        }

        // work() parses challenges the same way and must reject instead of panicking.
        let input = format!("{}{}", '\u{3042}', "a".repeat(75));
        assert!(Pow::work(&input).is_err());
    }

    #[test]
    fn test_control_bytes_never_panic() {
        Pow::init(SECRET.to_string());

        // std's is_ascii() lets every control byte through, so the parsers must reject them
        // cleanly instead of panicking: sweep each control byte through every position of an
        // otherwise valid-shaped input.
        for control in (0x00u8..=0x1f).chain([0x7f]) {
            for pos in 0..78usize {
                let mut bytes = format!("1{}", "a".repeat(77)).into_bytes();
                bytes[pos] = control;
                let input = String::from_utf8(bytes).unwrap();
                assert!(
                    Pow::validate(&input).is_err(),
                    "control byte {control:#04X} at byte {pos}"
                );
            }
        }
    }
}
