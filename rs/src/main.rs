//! Native fast paths for cpu-wait. Commander handles every other invocation.
mod js_fallback;
#[cfg(target_os = "linux")]
mod linux;

use std::{
    env,
    io::{self, Write},
};

struct Settings {
    threshold: f64,
    duration: f64,
    interval: f64,
    quiet: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            threshold: 80.,
            duration: 3.,
            interval: 3.,
            quiet: false,
        }
    }
}

// Accept unambiguous complete numbers only. Commander also accepts parseFloat
// prefixes, combined short options and attached values; it handles those itself.
fn settings(args: &[String]) -> Option<Settings> {
    let mut result = Settings::default();
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        let field = match arg.as_str() {
            "-q" | "--quiet" => {
                result.quiet = true;
                continue;
            }
            "-t" | "--threshold" => &mut result.threshold,
            "-d" | "--duration" => &mut result.duration,
            "-i" | "--interval" => &mut result.interval,
            _ => return None,
        };
        let value: f64 = args.next()?.parse().ok()?;
        if !value.is_finite() {
            return None;
        }
        *field = value;
    }
    Some(result)
}

fn answer(args: &[String]) -> Result<i32, js_fallback::HandBack> {
    if matches!(args, [arg] if arg == "--version" || arg == "-V") {
        js_fallback::commit();
        let _ = writeln!(io::stdout(), "{}", env!("CARGO_PKG_VERSION"));
        return Ok(0);
    }
    let opts = settings(args).ok_or(js_fallback::HandBack)?;
    let error = if !(0.0..=100.0).contains(&opts.threshold) {
        Some("Threshold must be between 0 and 100")
    } else if opts.duration < 0.0 {
        Some("Duration must be a positive number")
    } else if opts.interval <= 0.0 {
        Some("Interval must be a positive number")
    } else {
        None
    };
    if let Some(message) = error {
        js_fallback::commit();
        let _ = writeln!(io::stderr(), "Error: {message}");
        return Ok(1);
    }
    // Keep Node's timer overflow/warning paths and command execution in the
    // original entry. A quiet wait can return to JS without duplicating output.
    #[cfg(target_os = "linux")]
    if opts.quiet && opts.interval * 1000.0 <= i32::MAX as f64 {
        let interval = std::time::Duration::from_millis((opts.interval * 1000.).max(1.) as u64);
        linux::wait(
            opts.threshold,
            std::time::Duration::try_from_secs_f64(opts.duration)
                .map_err(|_| js_fallback::HandBack)?,
            interval,
        )?;
        return Ok(0);
    }
    Err(js_fallback::HandBack)
}

fn main() {
    let args: Option<Vec<String>> = env::args_os()
        .skip(1)
        .map(|s| s.into_string().ok())
        .collect();
    if let Some(args) = args {
        if env::var_os("CPU_WAIT_NO_NATIVE").is_none()
            && env::var_os("NODE_OPTIONS").is_none()
            && env::var_os("NODE_DEBUG").is_none()
            && env::var_os("NODE_V8_COVERAGE").is_none()
        {
            if let Some(code) = js_fallback::attempt(|| answer(&args)) {
                std::process::exit(code);
            }
        }
    }
    js_fallback::run("cpu-wait.js")
}
