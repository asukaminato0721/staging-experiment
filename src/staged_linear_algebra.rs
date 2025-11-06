mod complex {
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Complex {
        pub re: f64,
        pub im: f64,
    }

    impl Complex {
        pub fn new(re: f64, im: f64) -> Self {
            Self { re, im }
        }

        pub const fn zero() -> Self {
            Self { re: 0.0, im: 0.0 }
        }

        pub fn add(self, other: Self) -> Self {
            Self {
                re: self.re + other.re,
                im: self.im + other.im,
            }
        }

        pub fn mul(self, other: Self) -> Self {
            Self {
                re: self.re * other.re - self.im * other.im,
                im: self.re * other.im + self.im * other.re,
            }
        }

        pub fn scale(self, scalar: f64) -> Self {
            Self {
                re: self.re * scalar,
                im: self.im * scalar,
            }
        }
    }
}

use complex::Complex;

const COMPLEX_LEN: usize = 3;
const DEMO_ROWS: usize = 3;
const DEMO_COLS: usize = 3;
const MATRIX: [f64; DEMO_ROWS * DEMO_COLS] = [
    1.0, 2.0, 3.0, //
    0.0, 1.0, 4.0, //
    5.0, 6.0, 0.0,
];
const VECTOR: [f64; DEMO_COLS] = [1.0, 2.0, -1.0];
const PARTIAL_TEMPLATE: [Option<f64>; DEMO_ROWS * DEMO_COLS] = [
    Some(1.0),
    None,
    Some(0.5),
    None,
    Some(1.0),
    None,
    Some(-1.0),
    Some(2.0),
    None,
];
const DYNAMIC_VALUES: [f64; 4] = [2.0, 4.0, 3.5, 1.5];
const PERF_ITERATIONS: usize = 20_000;

use std::time::Instant;

fn complex_axpy<const N: usize>(
    alpha: Complex,
    x: &[Complex; N],
    y: &[Complex; N],
) -> [Complex; N] {
    let mut out = [Complex::zero(); N];
    for i in 0..N {
        out[i] = alpha.mul(x[i]).add(y[i]);
    }
    out
}

#[crabtime::expression]
fn gen_complex_axpy(pattern!($len_arg:expr): _) {
    let len: usize = expand!($len_arg);
    assert!(len > 0, "complex axpy requires non-empty vectors");
    let mut body = String::new();
    for idx in 0..len {
        body.push_str(&crabtime::quote! {
            {
                let x_i = x[{{idx}}];
                let y_i = y[{{idx}}];
                let prod = Complex {
                    re: alpha.re * x_i.re - alpha.im * x_i.im,
                    im: alpha.re * x_i.im + alpha.im * x_i.re,
                };
                out[{{idx}}] = Complex {
                    re: prod.re + y_i.re,
                    im: prod.im + y_i.im,
                };
            }
        });
        if idx + 1 < len {
            body.push('\n');
        }
    }

    let generated = crabtime::quote! {
        move |alpha: Complex, x: &[Complex; {{len}}], y: &[Complex; {{len}}]| -> [Complex; {{len}}] {
            let mut out: [Complex; {{len}}] = [Complex::zero(); {{len}}];
            {{body}}
            out
        }
    };
    println!("[DEBUG] gen_complex_axpy(len={len}) produced:\n{generated}");
    crabtime::output! {
        {{generated}}
    }
}

fn mvmul(rows: usize, cols: usize, matrix: &[f64], vector: &[f64]) -> Vec<f64> {
    assert_eq!(matrix.len(), rows * cols);
    assert_eq!(vector.len(), cols);
    let mut out = vec![0.0f64; rows];
    for r in 0..rows {
        let mut acc = 0.0;
        for c in 0..cols {
            acc += matrix[r * cols + c] * vector[c];
        }
        out[r] = acc;
    }
    out
}

#[crabtime::expression]
fn gen_mvmul_known_dims(pattern!($rows_arg:expr, $cols_arg:expr): _) {
    let rows: usize = expand!($rows_arg);
    let cols: usize = expand!($cols_arg);
    assert!(rows > 0 && cols > 0);
    let matrix_len = rows * cols;
    let mut rows_body = String::new();
    for r in 0..rows {
        rows_body.push_str("{\n    let mut acc = 0.0f64;\n");
        for c in 0..cols {
            let idx = r * cols + c;
            rows_body.push_str(&format!("    acc += matrix[{idx}] * vector[{c}];\n"));
        }
        rows_body.push_str(&format!("    out[{r}] = acc;\n}}\n"));
    }

    let generated = crabtime::quote! {
        move |matrix: &[f64; {{matrix_len}}], vector: &[f64; {{cols}}]| -> [f64; {{rows}}] {
            let mut out = [0.0f64; {{rows}}];
            {{rows_body}}
            out
        }
    };
    println!("[DEBUG] gen_mvmul_known_dims(rows={rows}, cols={cols}) produced:\n{generated}");
    crabtime::output! {
        {{generated}}
    }
}

#[crabtime::expression]
fn gen_mvmul_partially_known(pattern!($rows_arg:expr, $cols_arg:expr, $matrix_arg:expr): _) {
    let rows: usize = expand!($rows_arg);
    let cols: usize = expand!($cols_arg);
    let matrix: Vec<Option<f64>> = expand!($matrix_arg);
    assert_eq!(matrix.len(), rows * cols);
    let dynamic_len = matrix.iter().filter(|value| value.is_none()).count();

    let mut rows_body = String::new();
    let mut dynamic_index = 0usize;
    for r in 0..rows {
        rows_body.push_str("{\n    let mut acc = 0.0f64;\n");
        for c in 0..cols {
            let matrix_index = r * cols + c;
            match matrix[matrix_index] {
                Some(value) => {
                    rows_body.push_str(&format!("    acc += {value}f64 * vector[{c}];\n"));
                }
                None => {
                    let dyn_idx = dynamic_index;
                    dynamic_index += 1;
                    rows_body.push_str(&format!(
                        "    acc += dynamic_matrix[{dyn_idx}] * vector[{c}];\n"
                    ));
                }
            }
        }
        rows_body.push_str(&format!("    out[{r}] = acc;\n}}\n"));
    }

    let generated = crabtime::quote! {
        move |dynamic_matrix: &[f64; {{dynamic_len}}], vector: &[f64; {{cols}}]| -> [f64; {{rows}}] {
            let mut out = [0.0f64; {{rows}}];
            {{rows_body}}
            out
        }
    };
    println!(
        "[DEBUG] gen_mvmul_partially_known(rows={rows}, cols={cols}, dynamic={dynamic_len}) produced:\n{generated}"
    );
    crabtime::output! {
        {{generated}}
    }
}

pub fn run_examples() {
    println!("== Sections 4 & 5: Linear algebra DSL ==");

    // Complex axpy example
    let alpha = Complex::new(0.5, -0.25);
    let x = [
        Complex::new(1.0, 0.0),
        Complex::new(0.0, 1.0),
        Complex::new(1.0, 1.0),
    ];
    let y = [
        Complex::new(0.5, 0.5),
        Complex::new(-0.5, 0.75),
        Complex::new(2.0, 1.5),
    ];

    let baseline = complex_axpy::<COMPLEX_LEN>(alpha, &x, &y);
    let staged_fn = gen_complex_axpy!(3usize);
    let staged = staged_fn(alpha, &x, &y);
    assert_eq!(baseline, staged);
    println!(
        "complex axpy baseline vs staged match for len {}",
        COMPLEX_LEN
    );

    let mut baseline_norm = 0.0;
    let baseline_start = Instant::now();
    for _ in 0..PERF_ITERATIONS {
        let res = complex_axpy::<COMPLEX_LEN>(alpha, &x, &y);
        baseline_norm += res[0].re;
    }
    let baseline_elapsed = baseline_start.elapsed();

    let mut staged_norm = 0.0;
    let staged_start = Instant::now();
    for _ in 0..PERF_ITERATIONS {
        let res = staged_fn(alpha, &x, &y);
        staged_norm += res[0].re;
    }
    let staged_elapsed = staged_start.elapsed();
    println!(
        "complex axpy timing iterations={} -> baseline {:?}, staged {:?}, checksum {:.6}",
        PERF_ITERATIONS,
        baseline_elapsed,
        staged_elapsed,
        baseline_norm - staged_norm
    );

    // Matrix-vector multiplication
    let baseline_mv = mvmul(DEMO_ROWS, DEMO_COLS, &MATRIX, &VECTOR);
    let staged_mv_fn = gen_mvmul_known_dims!(3usize, 3usize);
    let staged_mv = staged_mv_fn(&MATRIX, &VECTOR);
    assert_eq!(baseline_mv, staged_mv.to_vec());
    println!("matrix-vector known dims specialization ok");

    let mut mv_baseline_acc = 0.0;
    let mv_baseline_start = Instant::now();
    for _ in 0..PERF_ITERATIONS {
        let res = mvmul(DEMO_ROWS, DEMO_COLS, &MATRIX, &VECTOR);
        mv_baseline_acc += res[0];
    }
    let mv_baseline_elapsed = mv_baseline_start.elapsed();

    let mut mv_staged_acc = 0.0;
    let mv_staged_start = Instant::now();
    for _ in 0..PERF_ITERATIONS {
        let res = staged_mv_fn(&MATRIX, &VECTOR);
        mv_staged_acc += res[0];
    }
    let mv_staged_elapsed = mv_staged_start.elapsed();
    println!(
        "mvmul known dims timing -> baseline {:?}, staged {:?}, checksum {:.6}",
        mv_baseline_elapsed,
        mv_staged_elapsed,
        mv_baseline_acc - mv_staged_acc
    );

    // Partially known matrix
    let partial_matrix = PARTIAL_TEMPLATE.to_vec();
    let dynamic_values = DYNAMIC_VALUES;

    let staged_partial = gen_mvmul_partially_known!(
        3usize,
        3usize,
        vec![
            Some(1.0),
            None,
            Some(0.5),
            None,
            Some(1.0),
            None,
            Some(-1.0),
            Some(2.0),
            None,
        ]
    );
    let staged_result = staged_partial(&dynamic_values, &VECTOR);

    // Compute baseline by substituting unknown values.
    let mut full_matrix = [0.0f64; DEMO_ROWS * DEMO_COLS];
    let mut dynamic_iter = dynamic_values.iter();
    for (idx, entry) in partial_matrix.iter().enumerate() {
        match entry {
            Some(v) => full_matrix[idx] = *v,
            None => {
                full_matrix[idx] = *dynamic_iter.next().expect("exhausted dynamic values");
            }
        }
    }
    let baseline_partial = mvmul(DEMO_ROWS, DEMO_COLS, &full_matrix, &VECTOR);
    assert_eq!(baseline_partial, staged_result.to_vec());
    println!(
        "matrix-vector specialization with partially known entries ok ({} dynamic entries)",
        dynamic_values.len()
    );

    let mut partial_baseline_acc = 0.0;
    let partial_baseline_start = Instant::now();
    for _ in 0..PERF_ITERATIONS {
        let res = mvmul(DEMO_ROWS, DEMO_COLS, &full_matrix, &VECTOR);
        partial_baseline_acc += res[1];
    }
    let partial_baseline_elapsed = partial_baseline_start.elapsed();

    let mut partial_staged_acc = 0.0;
    let partial_staged_start = Instant::now();
    for _ in 0..PERF_ITERATIONS {
        let res = staged_partial(&dynamic_values, &VECTOR);
        partial_staged_acc += res[1];
    }
    let partial_staged_elapsed = partial_staged_start.elapsed();
    println!(
        "mvmul partial timing -> baseline {:?}, staged {:?}, checksum {:.6}",
        partial_baseline_elapsed,
        partial_staged_elapsed,
        partial_baseline_acc - partial_staged_acc
    );
}
