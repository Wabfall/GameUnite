//! Panics go to the log file. A release build on Windows has no console (`windows_subsystem`),
//! so without this hook a crash leaves no trace for a bug report.

use std::any::Any;
use std::panic::Location;

/// Keeps the default hook (stderr, backtrace) and logs the panic first.
pub fn install() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let thread = std::thread::current();
        tracing::error!(
            "panic in thread {}: {}",
            thread.name().unwrap_or("<unnamed>"),
            message(info.payload(), info.location())
        );
        previous(info);
    }));
}

/// `<text> at <file>:<line>:<column>`; the text of a `panic!` is a `&str` or a `String`.
fn message(payload: &(dyn Any + Send), location: Option<&Location<'_>>) -> String {
    let text = payload
        .downcast_ref::<&str>()
        .copied()
        .or_else(|| payload.downcast_ref::<String>().map(String::as_str))
        .unwrap_or("(no message)");
    match location {
        Some(l) => format!("{text} at {}:{}:{}", l.file(), l.line(), l.column()),
        None => text.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn static_text_with_its_location() {
        let here = Location::caller();
        let m = message(&"boom", Some(here));
        assert!(m.starts_with("boom at "), "{m}");
        assert!(m.contains("panic_log.rs:"), "{m}");
    }

    #[test]
    fn formatted_text() {
        let payload: Box<dyn Any + Send> = Box::new(format!("bad index {}", 3));
        assert_eq!(message(payload.as_ref(), None), "bad index 3");
    }

    #[test]
    fn other_payloads() {
        assert_eq!(message(&42_u32, None), "(no message)");
    }
}
