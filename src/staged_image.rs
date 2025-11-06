#[derive(Clone, Debug)]
pub struct GrayImage {
    width: usize,
    height: usize,
    data: Vec<f32>,
}

impl GrayImage {
    pub fn new(width: usize, height: usize, data: Vec<f32>) -> Self {
        assert_eq!(data.len(), width * height);
        Self {
            width,
            height,
            data,
        }
    }

    pub fn width(&self) -> usize {
        self.width
    }

    pub fn height(&self) -> usize {
        self.height
    }

    pub fn data(&self) -> &[f32] {
        &self.data
    }

    pub fn map_pixels(&self, f: impl Fn(f32) -> f32) -> Self {
        let mapped = self.data.iter().copied().map(f).collect();
        Self::new(self.width, self.height, mapped)
    }

    pub fn blend(&self, other: &Self, alpha: f32) -> Self {
        assert_eq!(self.width, other.width);
        assert_eq!(self.height, other.height);
        let beta = 1.0 - alpha;
        let blended = self
            .data
            .iter()
            .zip(other.data.iter())
            .map(|(&p, &q)| (alpha * p + beta * q).clamp(0.0, 1.0))
            .collect();
        Self::new(self.width, self.height, blended)
    }
}

type PipelineSpec = Vec<(&'static str, usize, Option<usize>, f32)>;
const PERF_ITERATIONS: usize = 10_000;

use std::time::Instant;

fn execute_pipeline(
    input_count: usize,
    steps: &PipelineSpec,
    output_index: usize,
    provided: &[GrayImage],
) -> GrayImage {
    assert_eq!(provided.len(), input_count);
    let mut cache: Vec<GrayImage> = provided.to_vec();
    for (op, a, b, scalar) in steps.iter().copied() {
        let image = match op {
            "negate" => cache[a].map_pixels(|p| 1.0 - p),
            "brightness" => cache[a].map_pixels(|p| (p + scalar).clamp(0.0, 1.0)),
            "threshold" => cache[a].map_pixels(|p| if p >= scalar { 1.0 } else { 0.0 }),
            "blend" => {
                let b_idx = b.expect("blend expects second source");
                cache[a].blend(&cache[b_idx], scalar)
            }
            other => panic!("unsupported op {other}"),
        };
        cache.push(image);
    }
    cache[output_index].clone()
}

#[crabtime::expression]
fn compile_image_pipeline(pattern!($inputs_arg:expr, $steps_arg:expr, $output_arg:expr): _) {
    let input_count: usize = expand!($inputs_arg);
    let steps: Vec<(&str, usize, Option<usize>, f32)> = expand!($steps_arg);
    let output_index: usize = expand!($output_arg);

    let total_values = input_count + steps.len();
    let mut body = String::new();
    body.push_str(&crabtime::quote! {
        let mut cache: Vec<GrayImage> = Vec::with_capacity({{total_values}});
    });
    body.push('\n');
    for idx in 0..input_count {
        body.push_str(&crabtime::quote! {
            cache.push(inputs[{{idx}}].clone());
        });
        body.push('\n');
    }

    for (step_idx, (op, a, b, scalar)) in steps.iter().enumerate() {
        let quoted = match *op {
            "negate" => crabtime::quote! {
                {
                    let image = cache[{{a}}].map_pixels(|p| 1.0 - p);
                    cache.push(image);
                }
            },
            "brightness" => crabtime::quote! {
                {
                    let image = cache[{{a}}].map_pixels(|p| (p + {{scalar}}f32).clamp(0.0, 1.0));
                    cache.push(image);
                }
            },
            "threshold" => crabtime::quote! {
                {
                    let image = cache[{{a}}].map_pixels(|p| if p >= {{scalar}}f32 { 1.0 } else { 0.0 });
                    cache.push(image);
                }
            },
            "blend" => {
                let other = b.expect("blend requires second source");
                crabtime::quote! {
                    {
                        let image = cache[{{a}}].blend(&cache[{{other}}], {{scalar}}f32);
                        cache.push(image);
                    }
                }
            }
            other => panic!("unsupported op {other}"),
        };
        body.push_str(&quoted);
        if step_idx + 1 < steps.len() {
            body.push('\n');
        }
    }

    let generated = crabtime::quote! {
        move |inputs: &[GrayImage]| -> GrayImage {
            assert_eq!(inputs.len(), {{input_count}});
            {{body}}
            cache[{{output_index}}].clone()
        }
    };
    println!(
        "[DEBUG] compile_image_pipeline(inputs={input_count}, steps={}, output={output_index}) produced:\n{generated}",
        steps.len()
    );
    crabtime::output! {
        {{generated}}
    }
}

fn gradient_image(width: usize, height: usize) -> GrayImage {
    let mut data = Vec::with_capacity(width * height);
    for y in 0..height {
        for x in 0..width {
            let value = (x as f32 / width as f32 * 0.6) + (y as f32 / height as f32 * 0.4);
            data.push(value.clamp(0.0, 1.0));
        }
    }
    GrayImage::new(width, height, data)
}

fn demo_pipeline_spec() -> (usize, PipelineSpec, usize) {
    (
        1,
        vec![
            ("brightness", 0, None, 0.1),
            ("threshold", 1, None, 0.5),
            ("negate", 2, None, 0.0),
            ("blend", 3, Some(0), 0.3),
        ],
        4,
    )
}

pub fn run_examples() {
    println!("== Section 6: Image DSL ==");
    let (inputs, spec, output_idx) = demo_pipeline_spec();
    let input_image = gradient_image(8, 8);
    let interpreted = execute_pipeline(inputs, &spec, output_idx, &[input_image.clone()]);

    let compiled_fn = compile_image_pipeline!(
        1usize,
        vec![
            ("brightness", 0usize, None, 0.1f32),
            ("threshold", 1usize, None, 0.5f32),
            ("negate", 2usize, None, 0.0f32),
            ("blend", 3usize, Some(0usize), 0.3f32),
        ],
        4usize
    );
    let compiled_result = compiled_fn(&[input_image.clone()]);

    assert_eq!(interpreted.data(), compiled_result.data());
    println!(
        "image pipeline produced consistent result ({}x{})",
        interpreted.width(),
        interpreted.height()
    );

    let mut interpreted_sum = 0.0f32;
    let interpreted_start = Instant::now();
    for _ in 0..PERF_ITERATIONS {
        let result = execute_pipeline(inputs, &spec, output_idx, &[input_image.clone()]);
        interpreted_sum += result.data()[0];
    }
    let interpreted_elapsed = interpreted_start.elapsed();

    let mut compiled_sum = 0.0f32;
    let compiled_start = Instant::now();
    for _ in 0..PERF_ITERATIONS {
        let result = compiled_fn(&[input_image.clone()]);
        compiled_sum += result.data()[0];
    }
    let compiled_elapsed = compiled_start.elapsed();

    println!(
        "image pipeline timing iterations={} -> interpreted {:?}, compiled {:?}, checksum {:.6}",
        PERF_ITERATIONS,
        interpreted_elapsed,
        compiled_elapsed,
        (interpreted_sum - compiled_sum) as f64
    );
}
