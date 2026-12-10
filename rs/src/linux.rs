use crate::js_fallback::HandBack;
use std::{
    fs, thread,
    time::{Duration, Instant},
};

// libuv reports user/nice/system/idle/irq for each CPU. node-os-utils averages
// these counters over the online CPUs at each sample and rounds to 0.01%.
fn average(stat: &str) -> Option<(f64, f64)> {
    let mut count = 0usize;
    let (mut idle, mut total) = (0u64, 0u64);
    for row in stat
        .lines()
        .skip(1)
        .take_while(|row| row.starts_with("cpu"))
    {
        let mut fields = row.split_ascii_whitespace();
        let cpu: usize = fields.next()?.strip_prefix("cpu")?.parse().ok()?;
        if cpu >= 8192 {
            return None;
        }
        let mut ticks = || fields.next()?.parse::<u64>().ok();
        let (user, nice, sys, rest) = (ticks()?, ticks()?, ticks()?, ticks()?);
        let _iowait = ticks()?;
        let irq = ticks()?;
        total += user + nice + sys + rest + irq;
        idle += rest;
        count += 1;
    }
    (count > 0).then(|| (idle as f64 / count as f64, total as f64 / count as f64))
}

fn sample() -> Result<(f64, f64), HandBack> {
    average(&fs::read_to_string("/proc/stat").map_err(|_| HandBack)?).ok_or(HandBack)
}

extern "C" fn interrupted(_: libc::c_int) {
    const NOTICE: &[u8] = b"\nCPU Wait: Interrupted by user\n";
    // Both operations are async-signal-safe. Match the CLI's SIGINT output
    // even in quiet mode, including during a long interval between samples.
    unsafe {
        libc::write(libc::STDOUT_FILENO, NOTICE.as_ptr().cast(), NOTICE.len());
        libc::_exit(130);
    }
}

pub fn wait(threshold: f64, duration: Duration, interval: Duration) -> Result<(), HandBack> {
    let previous =
        unsafe { libc::signal(libc::SIGINT, interrupted as *const () as libc::sighandler_t) };
    if previous == libc::SIG_ERR {
        return Err(HandBack);
    }
    let result = monitor(threshold, duration, interval);
    unsafe {
        libc::signal(libc::SIGINT, previous);
    }
    result
}

fn monitor(threshold: f64, duration: Duration, interval: Duration) -> Result<(), HandBack> {
    let mut low_since: Option<Instant> = None;
    loop {
        let (idle, total) = sample()?;
        thread::sleep(Duration::from_secs(1));
        let (next_idle, next_total) = sample()?;
        let usage = (10000. - (10000. * (next_idle - idle) / (next_total - total)).round()) / 100.;
        let now = Instant::now();
        if usage < threshold {
            if let Some(start) = low_since {
                if now.duration_since(start) >= duration {
                    return Ok(());
                }
            } else {
                low_since = Some(now);
            }
        } else {
            low_since = None;
        }
        thread::sleep(interval);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn samples_the_same_five_counters_per_cpu_as_node() {
        assert_eq!(
            average("cpu 12345\ncpu0 10 2 3 40 100 5 70\ncpu1 8 2 6 80 20 4 10\nintr 90"),
            Some((60., 80.))
        );
        assert_eq!(average("cpu 0\n"), None);
    }
}
