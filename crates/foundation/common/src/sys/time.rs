use once_cell::sync::Lazy;

static START_TIME: Lazy<instant::Instant> = Lazy::new(instant::Instant::now);

pub fn now() -> f64 {
    START_TIME.elapsed().as_secs_f64() * 1000.0
}
