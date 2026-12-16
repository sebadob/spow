// This main function is only used for determining time taken for a given difficulty
#[cfg(feature = "server")]
fn main() -> Result<(), spow::pow::PowError> {
    use spow::pow::Pow;
    use std::env;

    let mut args = env::args();
    args.next();

    let difficulty = args
        .next()
        .expect("provide the difficulty as arg")
        .parse::<u8>()
        .expect("the difficulty cannot be parsed to u8 value");
    if !(10..100).contains(&difficulty) {
        panic!("The difficulty (first arg) must be 10 <= difficulty <= 99");
    }

    let it = args
        .next()
        .expect("provide the number of iterations as arg")
        .parse::<usize>()
        .expect("the number of iterations cannot be parsed to usize value");
    if it == 0 {
        panic!("The iterations (second arg) must not be 0");
    }
    if it < 100 {
        eprintln!("\nMake sure to have a high enough iterations (second arg) for good results.\n");
    }

    println!("Running v1 and v2 with difficulty {difficulty} and {it} iterations\n");

    Pow::init_random()?;

    let (v1_solve, v1_verify) = run(difficulty, it, Pow::with_difficulty)?;
    let (v2_solve, v2_verify) = run(difficulty, it, Pow::with_difficulty_v2)?;

    println!("v1 (single round):");
    print_row("  solve ", "ms", &v1_solve);
    print_row("  verify", "ns", &v1_verify);
    println!("\nv2 (chained rounds):");
    print_row("  solve ", "ms", &v2_solve);
    print_row("  verify", "ns", &v2_verify);

    Ok(())
}

#[cfg(feature = "server")]
fn run(
    difficulty: u8,
    it: usize,
    make: fn(u8, u32) -> Result<spow::pow::Pow, spow::pow::PowError>,
) -> Result<(Vec<u128>, Vec<u128>), spow::pow::PowError> {
    use std::time::Instant;

    let mut solve = Vec::with_capacity(it);
    let mut verify = Vec::with_capacity(it);
    for _ in 0..it {
        let p = make(difficulty, 60)?;
        let challenge = p.to_string();

        let start = Instant::now();
        let solved = spow::pow::Pow::work(&challenge)?;
        solve.push(start.elapsed().as_millis());

        let start = Instant::now();
        spow::pow::Pow::validate(&solved)?;
        verify.push(start.elapsed().as_nanos());
    }
    solve.sort_unstable();
    verify.sort_unstable();
    Ok((solve, verify))
}

#[cfg(feature = "server")]
fn print_row(label: &str, unit: &str, durations: &[u128]) {
    let percentile = |p: f64| -> u128 {
        if durations.is_empty() {
            return 0;
        }
        // Benchmark percentile index: iteration counts stay far below 2^53, so the f64 rounding is
        // exact enough here and the index is always a valid position in the sorted slice.
        #[allow(
            clippy::cast_precision_loss,
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss
        )]
        let idx = ((durations.len() as f64 - 1.0) * p).round() as usize;
        durations[idx]
    };

    println!(
        "{label} p0={}{}  p50={}{}  p99={}{}",
        percentile(0.0),
        unit,
        percentile(0.50),
        unit,
        percentile(0.99),
        unit
    );
}

#[cfg(not(feature = "server"))]
fn main() {
    panic!("Enabled the `server` feature to compile binary");
}
