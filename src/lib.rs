pub mod diagnostics;
mod integration;
mod settings;
mod store;
pub use settings::*;

use anyhow::{Context, Result, ensure};
use chrono::{Local, NaiveDate};
pub use integration::*;
use serde::{Deserialize, Serialize};
use std::{
    env,
    path::{Path, PathBuf},
};
pub use store::*;

pub fn home() -> Result<PathBuf> {
    if let Some(p) = env::var_os("TIMELINE_HOME").filter(|s| !s.is_empty()) {
        return Ok(p.into());
    }
    Ok(
        PathBuf::from(env::var_os("USERPROFILE").context("没有用户目录，请指定 TIMELINE_HOME")?)
            .join(".codex-timeline"),
    )
}
pub fn current_thread() -> Result<String> {
    let id = env::var("CODEX_THREAD_ID")
        .or_else(|_| env::var("CODEX_SESSION_ID"))
        .context("登记与记录请在对应的 Codex 对话中执行。也可使用桌面端粘贴对话链接")?;
    validate_thread(&id)?;
    Ok(id)
}
pub fn validate_thread(id: &str) -> Result<()> {
    ensure!(
        id.len() == 36
            && id
                .bytes()
                .enumerate()
                .all(|(i, c)| if matches!(i, 8 | 13 | 18 | 23) {
                    c == b'-'
                } else {
                    c.is_ascii_hexdigit()
                }),
        "需要有效的本地对话 UUID"
    );
    Ok(())
}
pub fn folder(p: &Path) -> Result<String> {
    ensure!(p.is_dir(), "项目目录不存在");
    let full = p.canonicalize()?;
    let root = full.to_str().context("目录需要 Unicode 路径")?;
    let root = root.strip_prefix(r"\\?\").unwrap_or(root);
    #[cfg(windows)]
    ensure!(root.as_bytes().get(1) == Some(&b':'), "只支持本地盘符路径");
    Ok(root.to_owned())
}

fn now() -> String {
    Local::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, false)
}
pub(crate) fn required(s: &str, limit: usize) -> Result<()> {
    ensure!(
        !s.trim().is_empty() && s.chars().count() <= limit && !s.contains('\0'),
        "内容不能为空或超过 {limit} 字"
    );
    Ok(())
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq, clap::ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    #[default]
    Active,
    Waiting,
    Blocked,
    Paused,
    Ready,
    Done,
}
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq, clap::ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    #[default]
    Progress,
    Decision,
    Status,
    Note,
}
#[derive(Default, Serialize, Deserialize, Clone, Debug)]
#[serde(default, deny_unknown_fields)]
pub struct State {
    pub status: Status,
    pub next: String,
    pub unresolved: String,
    pub reason: String,
    pub resume: String,
    pub follow_up: String,
}

#[derive(Default, Deserialize, Serialize, Debug)]
#[serde(default, deny_unknown_fields)]
pub struct Update {
    pub kind: Kind,
    pub summary: String,
    pub status: Option<Status>,
    pub next: Option<String>,
    pub unresolved: Option<String>,
    pub reason: Option<String>,
    pub resume: Option<String>,
    pub follow_up: Option<String>,
    pub decision: String,
    pub files: Vec<String>,
    pub rev: Option<i64>,
}

impl State {
    fn apply(&mut self, e: &Update) -> Result<()> {
        required(&e.summary, 4000)?;
        let changed = e.status.is_some_and(|s| s != self.status);
        if changed {
            self.status = e.status.unwrap();
            self.reason.clear();
            self.resume.clear();
            self.follow_up.clear();
        }
        for (dest, src) in [
            (&mut self.next, &e.next),
            (&mut self.unresolved, &e.unresolved),
            (&mut self.reason, &e.reason),
            (&mut self.resume, &e.resume),
            (&mut self.follow_up, &e.follow_up),
        ] {
            if let Some(v) = src {
                ensure!(v.chars().count() <= 4000, "字段过长");
                *dest = v.trim().to_owned();
            }
        }
        if self.status == Status::Waiting {
            ensure!(
                !self.reason.is_empty() && !self.resume.is_empty(),
                "等待时请记录等待原因和恢复条件"
            );
        }
        if !self.follow_up.is_empty() {
            let day = NaiveDate::parse_from_str(&self.follow_up, "%Y-%m-%d")
                .context("跟进日期应为 YYYY-MM-DD")?;
            ensure!(day.to_string() == self.follow_up, "跟进日期应为 YYYY-MM-DD");
        }
        ensure!(
            e.decision.chars().count() <= 4000 && e.files.len() <= 80,
            "一次最多 80 个文件，决策最多 4000 字"
        );
        if self.status == Status::Done {
            self.follow_up.clear();
        }
        Ok(())
    }
}
