//! The app's single `tracing` subscriber. Every event goes into a bounded
//! in-memory ring the UI streams (and can save), and to logcat on Android.

use std::collections::VecDeque;
use std::fmt::Write as _;
use std::sync::{Arc, Mutex};

use serde::Serialize;
use tracing::field::{Field, Visit};
use tracing::{Event, Level, Subscriber};
use tracing_subscriber::layer::{Context, SubscriberExt};
use tracing_subscriber::registry::LookupSpan;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::{EnvFilter, Layer, Registry, reload};

use crate::settings::LogLevel;

/// Lines kept in memory; older ones are dropped.
pub const CAPACITY: usize = 5000;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LogLine {
    pub seq: u64,
    /// Milliseconds since the Unix epoch.
    pub time: u64,
    pub level: &'static str,
    pub target: String,
    pub message: String,
}

impl LogLine {
    pub fn to_text(&self) -> String {
        format!(
            "{} {:>5} {}: {}",
            format_time(self.time),
            self.level.to_uppercase(),
            self.target,
            self.message
        )
    }
}

/// The ring buffer, shared by the subscriber layer and the UI commands.
#[derive(Default)]
pub struct LogBuffer {
    inner: Mutex<Ring>,
    notify: tokio::sync::Notify,
}

#[derive(Default)]
struct Ring {
    lines: VecDeque<LogLine>,
    next_seq: u64,
}

impl LogBuffer {
    pub fn push(&self, time: u64, level: &'static str, target: String, message: String) {
        if let Ok(mut ring) = self.inner.lock() {
            let seq = ring.next_seq;
            ring.next_seq += 1;
            if ring.lines.len() >= CAPACITY {
                ring.lines.pop_front();
            }
            ring.lines.push_back(LogLine {
                seq,
                time,
                level,
                target,
                message,
            });
        }
        self.notify.notify_one();
    }

    /// Lines with `seq >= from`, oldest first.
    pub fn since(&self, from: u64) -> Vec<LogLine> {
        match self.inner.lock() {
            Ok(ring) => ring.lines.iter().filter(|l| l.seq >= from).cloned().collect(),
            Err(_) => Vec::new(),
        }
    }

    /// Wait until a line is pushed.
    pub async fn changed(&self) {
        self.notify.notified().await
    }
}

/// Handle for changing the level at run time.
pub struct LogControl {
    reload: reload::Handle<EnvFilter, Registry>,
}

impl LogControl {
    pub fn set_level(&self, level: LogLevel) {
        if let Err(error) = self.reload.reload(filter(level)) {
            tracing::warn!(%error, "could not change the log level");
        }
    }
}

/// The filter for `level`: the app and the hd-* crates at that level,
/// everything else (Tauri, the webview glue) at warnings and up.
pub fn filter(level: LogLevel) -> EnvFilter {
    let l = level.as_str();
    EnvFilter::new(format!(
        "warn,hd_mobile_lib={l},hd_server={l},hd_patcher={l},hd_dumper={l}"
    ))
}

/// Install the subscriber. Call once, before anything logs.
pub fn init(level: LogLevel) -> (Arc<LogBuffer>, LogControl) {
    let buffer = Arc::new(LogBuffer::default());
    let (filter, reload) = reload::Layer::new(filter(level));
    let layer = BufferLayer {
        buffer: buffer.clone(),
    };
    // Fails only when a subscriber is already set (e.g. in tests).
    let _ = tracing_subscriber::registry().with(filter).with(layer).try_init();
    (buffer, LogControl { reload })
}

struct BufferLayer {
    buffer: Arc<LogBuffer>,
}

impl<S> Layer<S> for BufferLayer
where
    S: Subscriber + for<'a> LookupSpan<'a>,
{
    fn on_event(&self, event: &Event<'_>, ctx: Context<'_, S>) {
        let mut visitor = Fields::default();
        event.record(&mut visitor);
        let mut message = visitor.message;
        if !visitor.fields.is_empty() {
            if !message.is_empty() {
                message.push(' ');
            }
            message.push_str(&visitor.fields);
        }
        // Span names give context such as the game connection an event is in.
        if let Some(scope) = ctx.event_scope(event) {
            let spans: Vec<_> = scope.from_root().map(|s| s.name()).collect();
            if !spans.is_empty() {
                message = format!("[{}] {message}", spans.join(":"));
            }
        }
        let meta = event.metadata();
        let level = level_name(*meta.level());
        logcat(*meta.level(), meta.target(), &message);
        self.buffer
            .push(now_millis(), level, meta.target().to_string(), message);
    }
}

#[derive(Default)]
struct Fields {
    message: String,
    fields: String,
}

impl Visit for Fields {
    fn record_str(&mut self, field: &Field, value: &str) {
        if field.name() == "message" {
            self.message.push_str(value);
        } else {
            let _ = write!(self.fields, "{}={} ", field.name(), value);
        }
    }

    fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
        if field.name() == "message" {
            let _ = write!(self.message, "{value:?}");
        } else {
            let _ = write!(self.fields, "{}={:?} ", field.name(), value);
        }
    }
}

fn level_name(level: Level) -> &'static str {
    match level {
        Level::ERROR => "error",
        Level::WARN => "warn",
        Level::INFO => "info",
        Level::DEBUG => "debug",
        Level::TRACE => "trace",
    }
}

pub fn now_millis() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// `HH:MM:SS.mmm` in UTC; the export header records the date.
fn format_time(millis: u64) -> String {
    let secs = millis / 1000;
    format!(
        "{:02}:{:02}:{:02}.{:03}",
        (secs / 3600) % 24,
        (secs / 60) % 60,
        secs % 60,
        millis % 1000
    )
}

#[cfg(target_os = "android")]
fn logcat(level: Level, target: &str, message: &str) {
    use android_log_sys::{LogPriority, __android_log_write};
    use std::ffi::CString;
    let priority = match level {
        Level::ERROR => LogPriority::ERROR,
        Level::WARN => LogPriority::WARN,
        Level::INFO => LogPriority::INFO,
        Level::DEBUG => LogPriority::DEBUG,
        Level::TRACE => LogPriority::VERBOSE,
    };
    let text = format!("{target}: {message}").replace('\0', " ");
    if let (Ok(tag), Ok(text)) = (CString::new("hd-mobile"), CString::new(text)) {
        // SAFETY: both pointers are valid NUL-terminated strings for the call.
        unsafe {
            __android_log_write(priority as _, tag.as_ptr(), text.as_ptr());
        }
    }
}

#[cfg(not(target_os = "android"))]
fn logcat(level: Level, target: &str, message: &str) {
    // Desktop development: stderr stands in for logcat.
    if cfg!(debug_assertions) && !cfg!(test) {
        eprintln!("{level:>5} {target}: {message}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ring_is_bounded_and_sequenced() {
        let buffer = LogBuffer::default();
        for i in 0..CAPACITY + 10 {
            buffer.push(0, "info", "t".into(), format!("line {i}"));
        }
        let all = buffer.since(0);
        assert_eq!(all.len(), CAPACITY);
        assert_eq!(all[0].seq, 10);
        assert_eq!(all.last().unwrap().message, format!("line {}", CAPACITY + 9));
        assert_eq!(buffer.since(CAPACITY as u64 + 8).len(), 2);
    }

    #[test]
    fn text_format() {
        let line = LogLine {
            seq: 0,
            time: 3_723_004,
            level: "warn",
            target: "hd_server".into(),
            message: "hello".into(),
        };
        assert_eq!(line.to_text(), "01:02:03.004  WARN hd_server: hello");
    }
}
