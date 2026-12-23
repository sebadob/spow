use crate::work;

/// Solve the given Proof of Work
pub fn pow_work(input: &str) -> Result<String, String> {
    // Fixed-offset slicing downstream panics on non-char-boundaries, so reject non-ASCII up front.
    if !input.is_ascii() {
        return Err("Input must be ASCII".to_string());
    }

    if input.len() < 5 {
        return Err("Invalid input length".to_string());
    }

    match &input[..1] {
        "1" => Ok(work::v1(
            input,
            work::difficulty(input).map_err(|err| err.to_string())?,
        )),
        "2" => work::v2(
            input,
            work::difficulty(input).map_err(|err| err.to_string())?,
        )
        .ok_or("Difficulty too low for the round count".to_string()),
        _ => Err("Unknown version".to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::pow_work;

    #[test]
    fn test_non_ascii_input_is_rejected_without_panicking() {
        // A multibyte char straddling the difficulty slice at bytes 2..4.
        let mut bytes = format!("1{}", "a".repeat(77)).into_bytes();
        bytes[1..4].copy_from_slice(b"\xe3\x81\x82");
        let input = String::from_utf8(bytes).unwrap();
        assert!(pow_work(&input).is_err());
    }

    #[cfg(feature = "server")]
    mod roundtrip {
        use super::pow_work;
        use crate::pow::Pow;

        const SECRET: &str = "MySecureTestSecret1337";

        #[test]
        fn test_v2_roundtrip() {
            Pow::init(SECRET.to_string());
            let pow = Pow::with_difficulty(12, 60).unwrap();
            let challenge = pow.to_string();
            assert!(challenge.starts_with("2:"));

            let solved = pow_work(&challenge).unwrap();
            assert!(solved.starts_with("2:12:"));
            assert!(Pow::validate(&solved).is_ok());
        }

        #[test]
        fn test_v1_roundtrip() {
            Pow::init(SECRET.to_string());
            let pow = Pow::with_difficulty_v1(12, 60).unwrap();
            let challenge = pow.to_string();

            let solved = pow_work(&challenge).unwrap();
            assert!(solved.starts_with("1:12:"));
            assert!(Pow::validate(&solved).is_ok());
        }
    }
}
