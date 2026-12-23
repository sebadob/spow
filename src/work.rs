// Solve algorithms shared by `pow` (server) and `wasm` (client): those modules are feature-gated
// separately, so the constants and loops live here to keep a single source of truth.
use sha2::{Digest, Sha256};
use std::fmt::Write;
use std::num::ParseIntError;

// v2 chains `V2_ROUNDS` solve rounds. Each round appends its solution, separated by `:`, which is
// therefore reserved and must not appear inside a single solution.
pub(crate) const V2_ROUNDS: u8 = 4;
// Per-round difficulty offset for v2, equal to log2(V2_ROUNDS). Subtracting it keeps the total
// work at V2_ROUNDS * 2^(difficulty - offset), which matches the single-search work of v1 at the
// same difficulty value.
const V2_ROUND_DIFFICULTY_OFFSET: u8 = 2;

pub(crate) fn v1(input: &str, difficulty: u8) -> String {
    let mut counter: u64 = 0;
    let mut buf = String::with_capacity(8);

    loop {
        write!(buf, "{}", counter).unwrap();
        let hash = Sha256::new()
            .chain_update(input.as_bytes())
            .chain_update(buf.as_bytes())
            .finalize();

        if has_leading_zeros(hash.as_slice(), difficulty) {
            return format!("{}{}", input, counter);
        }

        counter += 1;
        buf.clear();
    }
}

pub(crate) fn v2(input: &str, difficulty: u8) -> Option<String> {
    let round_difficulty = round_difficulty(difficulty)?;

    // `input` is the challenge and ends with `:`, so the first solution is appended directly
    // and each further round is separated by another `:`.
    let mut solved = input.to_string();
    for round in 0..V2_ROUNDS {
        let mut counter: u64 = 0;
        let mut buf = String::with_capacity(4);

        loop {
            write!(buf, "{}", counter).unwrap();
            let hash = Sha256::new()
                .chain_update(solved.as_bytes())
                .chain_update(buf.as_bytes())
                .finalize();

            if has_leading_zeros(hash.as_slice(), round_difficulty) {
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

    Some(solved)
}

pub(crate) fn difficulty(input: &str) -> Result<u8, ParseIntError> {
    input[2..4].parse::<u8>()
}

/// Derive the per-round difficulty for v2 from the effective difficulty.
///
/// Each of the `V2_ROUNDS` searches needs `2^round_difficulty` trials, so subtracting
/// `V2_ROUND_DIFFICULTY_OFFSET` keeps the total work close to the single-search work of v1 at
/// the same difficulty value.
pub(crate) fn round_difficulty(difficulty: u8) -> Option<u8> {
    difficulty.checked_sub(V2_ROUND_DIFFICULTY_OFFSET)
}

/// Returns `true` when the first `count` bits of `input` are all zero.
#[must_use]
#[inline]
pub(crate) fn has_leading_zeros(input: &[u8], count: u8) -> bool {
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

#[cfg(test)]
mod tests {
    use super::has_leading_zeros;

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
                    has_leading_zeros(&input, count),
                    reference(&input, count),
                    "all zeros, len={len} count={count}"
                );
                for pos in 0..len {
                    input[pos] = 0x80;
                    assert_eq!(
                        has_leading_zeros(&input, count),
                        reference(&input, count),
                        "len={len} count={count} pos={pos}"
                    );
                    input[pos] = 0;
                }
            }
        }
    }
}
