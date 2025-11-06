use std::time::{Duration, Instant};

fn power_u64(exp: u64, base: u64) -> u64 {
    let mut result: u64 = 1;
    let mut exponent = exp;
    let mut acc: u64 = base;
    while exponent > 0 {
        if exponent & 1 == 1 {
            result = result.saturating_mul(acc);
        }
        exponent >>= 1;
        if exponent > 0 {
            acc = acc.saturating_mul(acc);
        }
    }
    result
}

fn power_f64(exp: u64, base: f64) -> f64 {
    let mut result = 1.0;
    let mut exponent = exp;
    let mut acc = base;
    while exponent > 0 {
        if exponent & 1 == 1 {
            result *= acc;
        }
        exponent >>= 1;
        if exponent > 0 {
            acc *= acc;
        }
    }
    result
}

#[crabtime::expression]
fn gen_power_u64(pattern!($exp_arg:expr): _) {
    let exp: u64 = expand!($exp_arg);

    fn emit(exp: u64) -> String {
        if exp == 0 {
            crabtime::quote! { 1u64 }
        } else if exp % 2 == 0 {
            let inner = emit(exp / 2);
            crabtime::quote! { square({{inner}}) }
        } else {
            let inner = emit(exp - 1);
            crabtime::quote! { base * {{inner}} }
        }
    }

    let body = emit(exp);
    let generated = crabtime::quote! {
        {
            #[inline(always)]
            fn square(x: u64) -> u64 { x.wrapping_mul(x) }
            #[inline(always)]
            fn generated(base: u64) -> u64 { {{body}} }
            generated
        }
    };
    println!("[DEBUG] gen_power_u64(exp={exp}) produced:\n{generated}");
    crabtime::output! {
        {{generated}}
    }
}

#[crabtime::expression]
fn gen_power_f64(pattern!($exp_arg:expr): _) {
    let exp: u64 = expand!($exp_arg);

    fn emit(exp: u64) -> String {
        if exp == 0 {
            crabtime::quote! { 1.0f64 }
        } else if exp % 2 == 0 {
            let inner = emit(exp / 2);
            crabtime::quote! { square({{inner}}) }
        } else {
            let inner = emit(exp - 1);
            crabtime::quote! { base * {{inner}} }
        }
    }

    let body = emit(exp);
    let generated = crabtime::quote! {
        {
            #[inline(always)]
            fn square(x: f64) -> f64 { x * x }
            #[inline(always)]
            fn generated(base: f64) -> f64 { {{body}} }
            generated
        }
    };
    println!("[DEBUG] gen_power_f64(exp={exp}) produced:\n{generated}");
    crabtime::output! {
        {{generated}}
    }
}

fn benchmark_u64(exp: u64, base: u64, iterations: usize, specialized: fn(u64) -> u64) -> Duration {
    let naive = || {
        let mut sink = 0;
        for _ in 0..iterations {
            sink = power_u64(exp, base);
        }
        sink
    };
    let staged = || {
        let mut sink = 0;
        for _ in 0..iterations {
            sink = specialized(base);
        }
        sink
    };

    let start = Instant::now();
    let naive_result = naive();
    let naive_elapsed = start.elapsed();

    let start = Instant::now();
    let staged_result = staged();
    let staged_elapsed = start.elapsed();

    assert_eq!(naive_result, staged_result);
    println!(
        "[power_rts] exp = {exp}, base = {base}, iterations = {iterations}, naive = {:?}, staged = {:?}",
        naive_elapsed, staged_elapsed
    );
    staged_elapsed
}

fn benchmark_f64(exp: u64, base: f64, iterations: usize, specialized: fn(f64) -> f64) -> Duration {
    let naive = || {
        let mut sink = 0.0;
        for _ in 0..iterations {
            sink = power_f64(exp, base);
        }
        sink
    };
    let staged = || {
        let mut sink = 0.0;
        for _ in 0..iterations {
            sink = specialized(base);
        }
        sink
    };

    let start = Instant::now();
    let naive_result = naive();
    let naive_elapsed = start.elapsed();

    let start = Instant::now();
    let staged_result = staged();
    let staged_elapsed = start.elapsed();

    assert!((naive_result - staged_result).abs() < 1e-9);
    println!(
        "[powerf_rts] exp = {exp}, base = {base:.2}, iterations = {iterations}, naive = {:?}, staged = {:?}",
        naive_elapsed, staged_elapsed
    );
    staged_elapsed
}

pub fn run_examples() {
    println!("== Section 2: Specializing power ==");

    let exponent_literal = 13;
    let base = 3u64;
    let specialized = gen_power_u64!(13);
    println!(
        "spower({exponent_literal}) applied to {base} => {}",
        specialized(base)
    );

    let exponent = 20;
    let base = 2.0f64;
    let specialized_f = gen_power_f64!(20);
    println!(
        "spowerf({exponent}) applied to {base} => {:.2}",
        specialized_f(base)
    );

    let iterations = 50_000;
    let specialized_u64 = gen_power_u64!(20);
    let specialized_f64 = gen_power_f64!(20);
    let _ = benchmark_u64(20, 2, iterations, specialized_u64);
    let _ = benchmark_f64(20, 2.0, iterations, specialized_f64);
}
