use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

/// Log levels in order of verbosity (lower = more verbose)
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LogLevel {
    Trace = 0,
    Debug = 1,
    Info = 2,
    Warn = 3,
    Error = 4,
    Off = 5,
}

impl LogLevel {
    pub fn as_str(&self) -> &'static str {
        match self {
            LogLevel::Trace => "TRACE",
            LogLevel::Debug => "DEBUG",
            LogLevel::Info => "INFO",
            LogLevel::Warn => "WARN",
            LogLevel::Error => "ERROR",
            LogLevel::Off => "OFF",
        }
    }

    pub fn prefix(&self) -> &'static str {
        match self {
            LogLevel::Trace => "[SPLASH TRACE]",
            LogLevel::Debug => "[SPLASH DEBUG]",
            LogLevel::Info => "[SPLASH INFO]",
            LogLevel::Warn => "[SPLASH WARN]",
            LogLevel::Error => "[SPLASH ERROR]",
            LogLevel::Off => "",
        }
    }
}

// Global state for logging control
static LOGGING_ENABLED: AtomicBool = AtomicBool::new(true);
static MIN_LOG_LEVEL: AtomicU8 = AtomicU8::new(LogLevel::Debug as u8);
static INCLUDE_LOCATION: AtomicBool = AtomicBool::new(false);

/// Enable or disable all logging at runtime
pub fn set_logging_enabled(enabled: bool) {
    LOGGING_ENABLED.store(enabled, Ordering::Relaxed);
}

/// Enable or disable including source file and line number in logs
pub fn set_include_location(include: bool) {
    INCLUDE_LOCATION.store(include, Ordering::Relaxed);
}

/// Check if source location is included in logs
pub fn is_location_included() -> bool {
    INCLUDE_LOCATION.load(Ordering::Relaxed)
}

/// Check if logging is currently enabled
pub fn is_logging_enabled() -> bool {
    LOGGING_ENABLED.load(Ordering::Relaxed)
}

/// Set the minimum log level (messages below this level will be filtered)
pub fn set_min_log_level(level: LogLevel) {
    MIN_LOG_LEVEL.store(level as u8, Ordering::Relaxed);
}

/// Get the current minimum log level
pub fn get_min_log_level() -> LogLevel {
    match MIN_LOG_LEVEL.load(Ordering::Relaxed) {
        0 => LogLevel::Trace,
        1 => LogLevel::Debug,
        2 => LogLevel::Info,
        3 => LogLevel::Warn,
        4 => LogLevel::Error,
        _ => LogLevel::Off,
    }
}

/// Check if a given log level should be output
#[inline]
pub fn should_log(level: LogLevel) -> bool {
    is_logging_enabled() && (level as u8) >= MIN_LOG_LEVEL.load(Ordering::Relaxed)
}

/// Internal logging function - use macros instead
#[doc(hidden)]
pub fn log(level: LogLevel, message: &str, file: &str, line: u32) {
    if !should_log(level) {
        return;
    }

    let formatted = if is_location_included() {
        format!("{} [{}:{}] {}", level.prefix(), file, line, message)
    } else {
        format!("{} {}", level.prefix(), message)
    };

    match level {
        LogLevel::Trace => log::trace!("{}", formatted),
        LogLevel::Debug => log::debug!("{}", formatted),
        LogLevel::Info => log::info!("{}", formatted),
        LogLevel::Warn => log::warn!("{}", formatted),
        LogLevel::Error => log::error!("{}", formatted),
        LogLevel::Off => {}
    }
}

/// Log a trace-level message (most verbose)
#[macro_export]
macro_rules! log_trace {
    ($($arg:tt)*) => {
        if $crate::sys::logger::should_log($crate::sys::logger::LogLevel::Trace) {
            $crate::sys::logger::log(
                $crate::sys::logger::LogLevel::Trace,
                &format!($($arg)*),
                file!(),
                line!()
            );
        }
    };
}

/// Log a debug-level message
#[macro_export]
macro_rules! log_debug {
    ($($arg:tt)*) => {
        if $crate::sys::logger::should_log($crate::sys::logger::LogLevel::Debug) {
            $crate::sys::logger::log(
                $crate::sys::logger::LogLevel::Debug,
                &format!($($arg)*),
                file!(),
                line!()
            );
        }
    };
}

/// Log an info-level message
#[macro_export]
macro_rules! log_info {
    ($($arg:tt)*) => {
        if $crate::sys::logger::should_log($crate::sys::logger::LogLevel::Info) {
            $crate::sys::logger::log(
                $crate::sys::logger::LogLevel::Info,
                &format!($($arg)*),
                file!(),
                line!()
            );
        }
    };
}

/// Log a warning-level message
#[macro_export]
macro_rules! log_warn {
    ($($arg:tt)*) => {
        if $crate::sys::logger::should_log($crate::sys::logger::LogLevel::Warn) {
            $crate::sys::logger::log(
                $crate::sys::logger::LogLevel::Warn,
                &format!($($arg)*),
                file!(),
                line!()
            );
        }
    };
}

/// Log an error-level message
#[macro_export]
macro_rules! log_error {
    ($($arg:tt)*) => {
        if $crate::sys::logger::should_log($crate::sys::logger::LogLevel::Error) {
            $crate::sys::logger::log(
                $crate::sys::logger::LogLevel::Error,
                &format!($($arg)*),
                file!(),
                line!()
            );
        }
    };
}

// Re-export macros at module level
pub use log_debug;
pub use log_error;
pub use log_info;
pub use log_trace;
pub use log_warn;
