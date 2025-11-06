mod power;
mod signal;
mod staged_image;
mod staged_linear_algebra;

fn main() {
    power::run_examples();
    signal::run_examples();
    staged_linear_algebra::run_examples();
    staged_image::run_examples();
}
