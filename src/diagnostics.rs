use crate::{Settings, home};
use anyhow::Result;
use chrono::Local;
use std::{backtrace::Backtrace, fs, io::Write, path::Path};

pub(crate) fn append(dir: &Path, level: &str, event: &str) -> Result<()> {
    fs::create_dir_all(dir)?;
    let now = Local::now();
    let name = format!("codex-timeline-{}.log", now.format("%Y-%m-%d"));
    let line = format!(
        "{} [{}] v{} pid={} {}\n",
        now.to_rfc3339_opts(chrono::SecondsFormat::Millis, false),
        level,
        env!("CARGO_PKG_VERSION"),
        std::process::id(),
        event
    );
    fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join(name))?
        .write_all(line.as_bytes())?;
    Ok(())
}
pub fn record(level: &str, event: &str) {
    let Ok(base) = home() else { return };
    let fallback = base.join("logs");
    let dir = Settings::load(&base).unwrap_or_default().log_dir(&base);
    if append(&dir, level, event).is_err() && dir != fallback {
        let _ = append(
            &fallback,
            level,
            &format!("log directory unavailable | {event}"),
        );
    }
}

// Payloads, SQL arguments, user paths and conversation identifiers never belong in logs.
pub fn error(scope: &str, err: &anyhow::Error) {
    let detail = if let Some(e) = err.downcast_ref::<std::io::Error>() {
        format!("io {:?} os={:?}", e.kind(), e.raw_os_error())
    } else if let Some(e) = err.downcast_ref::<rusqlite::Error>() {
        format!("sqlite {:?}", e.sqlite_error())
    } else if let Some(e) = err.downcast_ref::<serde_json::Error>() {
        format!("json {:?} {}:{}", e.classify(), e.line(), e.column())
    } else {
        // Keep application diagnostics, suppress arbitrary external command output.
        let msg = err.to_string();
        if msg.chars().count() <= 64
            && msg
                .chars()
                .all(|c| ('\u{4e00}'..='\u{9fff}').contains(&c) || "，。 、".contains(c))
        {
            msg
        } else {
            "operation failed".into()
        }
    };
    record("ERROR", &format!("{scope} | {detail}"));
}
pub fn install(component: &'static str) {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let loc = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_default();
        record(
            "PANIC",
            &format!("{component} {loc}\n{}", Backtrace::force_capture()),
        );
        previous(info);
    }));
}
