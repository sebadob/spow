use sha2::{Digest, Sha256};
use std::fmt::Write;

/// Solve the given Proof of Work
pub fn pow_work(input: &str) -> Result<String, String> {
    if input.len() < 5 {
        return Err("Invalid input length".to_string());
    }

    let version = &input[..1];
    if version != "1" {
        return Err("Unknown version".to_string());
    }

    let difficulty = input[2..4].parse::<u8>().map_err(|err| err.to_string())?;
    let mut counter: u64 = 0;
    let mut buf = String::with_capacity(8);

    loop {
        write!(buf, "{}", counter).unwrap();
        let hash = Sha256::new()
            .chain_update(input.as_bytes())
            .chain_update(buf.as_bytes())
            .finalize();

        if has_leading_zeros(hash.as_slice(), difficulty) {
            return Ok(format!("{}{}", input, counter));
        }

        counter += 1;
        buf.clear();
    }
}

#[inline]
fn has_leading_zeros(input: &[u8], count: u8) -> bool {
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
