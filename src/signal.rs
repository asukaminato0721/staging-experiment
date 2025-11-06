use std::cmp::min;
use std::time::Instant;

const MOVING_AVG_WIDTH: usize = 4;
const MOVING_AVG_COEFFS: [f64; MOVING_AVG_WIDTH] = [0.25; MOVING_AVG_WIDTH];
const PERF_ITERATIONS: usize = 25_000;

fn fir_filter(coeffs: &[f64], signal: &[f64]) -> Vec<f64> {
    let order = coeffs.len();
    if order == 0 {
        return signal.to_vec();
    }
    let mut output = Vec::with_capacity(signal.len());
    for i in 0..signal.len() {
        if i + 1 < order {
            output.push(signal[i]);
        } else {
            let mut acc = 0.0;
            for k in 0..order {
                acc += coeffs[k] * signal[i - k];
            }
            output.push(acc);
        }
    }
    output
}

#[crabtime::expression]
fn gen_fir_known_order(pattern!($order_arg:expr): _) {
    let order: usize = expand!($order_arg);
    assert!(order > 0, "order must be positive");

    let mut lines = String::new();
    for k in 0..order {
        let idx = if k == 0 {
            crabtime::quote! { xs[i] }
        } else {
            crabtime::quote! { xs[i - {{k}}] }
        };
        lines.push_str(&crabtime::quote! {
            acc += coeffs[{{k}}] * {{idx}};
        });
        if k + 1 < order {
            lines.push('\n');
        }
    }

    let generated = crabtime::quote! {
        move |coeffs: &[f64], xs: &[f64]| -> Vec<f64> {
            assert_eq!(coeffs.len(), {{order}});
            let mut out = Vec::with_capacity(xs.len());
            for i in 0..xs.len() {
                if i + 1 < {{order}} {
                    out.push(xs[i]);
                } else {
                    let mut acc = 0.0f64;
                    {{lines}}
                    out.push(acc);
                }
            }
            out
        }
    };
    println!("[DEBUG] gen_fir_known_order(order={order}) produced:\n{generated}");
    crabtime::output! {
        {{generated}}
    }
}

#[crabtime::expression]
fn gen_fir_known_coeffs(pattern!($coeffs_arg:expr): _) {
    let coeffs: Vec<f64> = expand!($coeffs_arg);
    assert!(
        !coeffs.is_empty(),
        "coefficient list must not be empty for specialization"
    );
    let order = coeffs.len();
    let mut lines = String::new();
    for (idx, coeff) in coeffs.iter().copied().enumerate() {
        let signal_expr = if idx == 0 {
            crabtime::quote! { xs[i] }
        } else {
            crabtime::quote! { xs[i - {{idx}}] }
        };
        lines.push_str(&crabtime::quote! {
            acc += {{coeff}}f64 * {{signal_expr}};
        });
        if idx + 1 < order {
            lines.push('\n');
        }
    }

    let generated = crabtime::quote! {
        move |xs: &[f64]| -> Vec<f64> {
            let mut out = Vec::with_capacity(xs.len());
            for i in 0..xs.len() {
                if i + 1 < {{order}} {
                    out.push(xs[i]);
                } else {
                    let mut acc = 0.0f64;
                    {{lines}}
                    out.push(acc);
                }
            }
            out
        }
    };
    println!("[DEBUG] gen_fir_known_coeffs(len={order}) produced:\n{generated}");
    crabtime::output! {
        {{generated}}
    }
}

fn impulse_signal(pos_a: usize, pos_b: usize, len: usize) -> Vec<f64> {
    let mut data = vec![0.0; len];
    if pos_a < len {
        data[pos_a] = 1.0;
    }
    if pos_b < len {
        data[pos_b] += 1.0;
    }
    data
}

pub fn run_examples() {
    println!("== Section 3: FIR filter specialization ==");
    let coeffs = MOVING_AVG_COEFFS.to_vec();
    let signal = impulse_signal(2, 5, 10);

    let baseline = fir_filter(&coeffs, &signal);
    println!("baseline FIR: {:?}", baseline);

    let specialized = gen_fir_known_order!(4usize);
    let staged = specialized(&coeffs, &signal);
    println!("staged by order: {:?}", staged);
    assert_eq!(baseline, staged);

    let specialized_coeffs = gen_fir_known_coeffs!(vec![0.25f64, 0.25f64, 0.25f64, 0.25f64]);
    let staged_coeffs = specialized_coeffs(&signal);
    println!("staged by coefficients: {:?}", staged_coeffs);
    assert_eq!(baseline, staged_coeffs);

    let noisy = impulse_signal(3, 3, 12);
    let baseline_noisy = fir_filter(&coeffs, &noisy);
    let staged_noisy = specialized(&coeffs, &noisy);
    assert_eq!(baseline_noisy, staged_noisy);

    // Performance comparison.
    let mut baseline_acc = 0.0;
    let baseline_start = Instant::now();
    for _ in 0..PERF_ITERATIONS {
        let result = fir_filter(&coeffs, &signal);
        baseline_acc += result[signal.len() - 1];
    }
    let baseline_elapsed = baseline_start.elapsed();

    let mut staged_acc = 0.0;
    let staged_start = Instant::now();
    for _ in 0..PERF_ITERATIONS {
        let result = specialized(&coeffs, &signal);
        staged_acc += result[signal.len() - 1];
    }
    let staged_elapsed = staged_start.elapsed();

    println!(
        "FIR timing iterations={} -> baseline {:?}, staged {:?}, checksum {:.3}",
        PERF_ITERATIONS,
        baseline_elapsed,
        staged_elapsed,
        baseline_acc - staged_acc
    );

    println!(
        "FIR specialization validated for len {}, boundary check {:?}",
        coeffs.len(),
        &baseline_noisy[..min(6, baseline_noisy.len())]
    );
}
