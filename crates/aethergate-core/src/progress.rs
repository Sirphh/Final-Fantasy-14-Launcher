/// Sanitized patch and launcher download measurements. UI layers choose their own units and labels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DownloadProgress {
    pub fraction: Option<f64>,
    pub bytes_per_second: Option<u64>,
    pub remaining_bytes: Option<u64>,
    pub eta_seconds: Option<u64>,
}

impl DownloadProgress {
    pub fn new(
        fraction: Option<f64>,
        bytes_per_second: Option<u64>,
        remaining_bytes: Option<u64>,
    ) -> Self {
        let speed = bytes_per_second.filter(|&n| n > 0);
        let eta_seconds = remaining_bytes
            .filter(|&n| n > 0)
            .zip(speed)
            .map(|(bytes, rate)| bytes.div_ceil(rate));
        Self {
            fraction: fraction.filter(|p| (0.0..=1.0).contains(p)),
            bytes_per_second: speed,
            remaining_bytes,
            eta_seconds,
        }
    }
}
