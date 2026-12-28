use anyhow::{Context, Result};
use clap::{Args, Parser, Subcommand};
use codex_timeline::*;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{fs, io, path::PathBuf};

#[derive(Parser)]
#[command(
    version,
    about = "Codex Timeline · 本地工作进度。仅限用户明确授权的任务与对话。"
)]
struct Cli {
    #[command(subcommand)]
    command: Cmd,
}
#[derive(Subcommand)]
enum Cmd {
    /// 查看内置 AGENTS.md
    Agents,
    /// 仅列出当前对话的授权和停用记录
    Mine,
    /// 创建项目任务并登记当前对话（不传 --consent 不写库）
    Register {
        #[arg(long)]
        root: PathBuf,
        #[arg(long)]
        project: String,
        /// 新项目必填，例如 '0x123456'。已有项目省略时继承原色
        #[arg(long)]
        color: Option<String>,
        #[arg(long)]
        task: String,
        #[arg(long, default_value = "")]
        category: String,
        /// 本项目内的对话简称，已有名称不会被覆盖
        #[arg(long)]
        thread_title: Option<String>,
        #[arg(long, required = true)]
        consent: bool,
    },
    /// 关联当前对话与已有任务
    Link {
        id: i64,
        #[arg(long)]
        thread_title: Option<String>,
        #[arg(long, required = true)]
        consent: bool,
    },
    /// 为当前已授权对话设置项目内的显示标题
    Name { id: i64, title: String },
    /// 停止当前对话对目标任务的监测，保留历史
    Stop { id: i64 },
    /// 按目录、关键字、状态过滤
    List {
        #[arg(long)]
        root: Option<PathBuf>,
        #[arg(long)]
        search: Option<String>,
        #[arg(long)]
        status: Option<Status>,
    },
    /// 查看任务现场、时间线与关联对话
    Show { id: i64 },
    /// 写入与用户约定的进度节点
    Log {
        id: i64,
        #[command(flatten)]
        fields: Box<Fields>,
        /// 已获用户明确同意记录这一节点
        #[arg(long, required = true)]
        confirmed: bool,
    },
    /// 仅补录当前已登记对话经用户核对的历史摘要，不改变当前现场
    Backfill {
        id: i64,
        #[arg(long)]
        json: String,
        #[arg(long, required = true)]
        confirmed: bool,
    },
    /// 核验本对话的 Git 提交并绑定署名
    Attach {
        id: i64,
        #[arg(default_value = "HEAD")]
        reference: String,
        /// 已获用户明确同意将此提交作为进度节点
        #[arg(long, required = true)]
        confirmed: bool,
    },
    /// 打开目标任务最近关联对话，或指定 --thread、--new
    Open {
        id: i64,
        #[arg(long, conflicts_with = "new")]
        thread: Option<String>,
        #[arg(long)]
        new: bool,
        /// 已在 Codex 中打开且包含项目的工作区目录
        #[arg(long, requires = "new")]
        workspace: Option<PathBuf>,
    },
    /// SQLite 一致性备份
    Backup,
    /// 导出含对话标识的 JSON 到私人数据目录
    Export,
    /// 可选 Stop/Interrupt 钩子，仅处理已有授权
    Hook,
}
#[derive(Args)]
struct Fields {
    /// UTF-8 JSON 文件，- 代表标准输入
    #[arg(long,conflicts_with_all=["summary","kind","status","next","unresolved","reason","resume","follow_up","decision","files","rev"])]
    json: Option<String>,
    #[arg(long, required_unless_present = "json")]
    summary: Option<String>,
    #[arg(long)]
    kind: Option<Kind>,
    #[arg(long)]
    status: Option<Status>,
    #[arg(long)]
    next: Option<String>,
    #[arg(long)]
    unresolved: Option<String>,
    #[arg(long)]
    reason: Option<String>,
    #[arg(long)]
    resume: Option<String>,
    #[arg(long)]
    follow_up: Option<String>,
    #[arg(long)]
    decision: Option<String>,
    #[arg(long = "file")]
    files: Vec<String>,
    #[arg(long)]
    rev: Option<i64>,
}
fn read_json<T: serde::de::DeserializeOwned>(path: String) -> Result<T> {
    let data = if path == "-" {
        io::read_to_string(io::stdin())?
    } else {
        fs::read_to_string(path)?
    };
    Ok(serde_json::from_str(data.trim_start_matches('\u{feff}'))?)
}
impl Fields {
    fn event(self) -> Result<Update> {
        if let Some(path) = self.json {
            return read_json(path);
        }
        Ok(Update {
            kind: self.kind.unwrap_or(if self.status.is_some() {
                Kind::Status
            } else {
                Kind::Progress
            }),
            summary: self.summary.unwrap_or_default(),
            status: self.status,
            next: self.next,
            unresolved: self.unresolved,
            reason: self.reason,
            resume: self.resume,
            follow_up: self.follow_up,
            decision: self.decision.unwrap_or_default(),
            files: self.files,
            rev: self.rev,
        })
    }
}
#[derive(Deserialize)]
struct Hook {
    hook_event_name: String,
    session_id: String,
    turn_id: String,
    cwd: PathBuf,
}

fn hook() -> Result<()> {
    let base = home()?;
    if !base.exists() {
        return Ok(());
    }
    let (_guard, dir) = active_dir(&base)?;
    if !dir.join("timeline.db").is_file() {
        return Ok(());
    }
    let h: Hook = serde_json::from_reader(io::stdin())?;
    if matches!(h.hook_event_name.as_str(), "Stop" | "Interrupt") {
        Db::open(&dir)?.activity(&h.session_id, &h.cwd, &h.turn_id, &h.hook_event_name)?;
    }
    Ok(())
}

fn execute(cmd: Cmd) -> Result<Value> {
    let base = home()?;
    if !base.exists() && matches!(cmd, Cmd::Mine | Cmd::List { .. }) {
        return Ok(json!([]));
    }
    let (_guard, dir) = active_dir(&base)?;
    if !dir.join("timeline.db").exists() && matches!(cmd, Cmd::Mine | Cmd::List { .. }) {
        return Ok(json!([]));
    }
    let mut db = Db::open(&dir)?;
    match cmd {
        Cmd::Mine => Ok(json!(db.mine(&current_thread()?)?)),
        Cmd::Register {
            root,
            project,
            color,
            task,
            category,
            thread_title,
            consent,
        } => {
            let id = db.register(
                Registration {
                    root: &root,
                    project: &project,
                    color: color.as_deref(),
                    title: &task,
                    category: &category,
                    thread_title: thread_title.as_deref(),
                },
                &current_thread()?,
                consent,
            )?;
            Ok(json!({"task":id,"registered":true}))
        }
        Cmd::Link {
            id,
            consent,
            thread_title,
        } => {
            db.link(id, &current_thread()?, consent, thread_title.as_deref())?;
            Ok(json!({"linked":id}))
        }
        Cmd::Name { id, title } => {
            db.name_thread(id, &current_thread()?, &title)?;
            Ok(json!({"task":id,"thread_title":title.trim()}))
        }
        Cmd::Stop { id } => {
            db.revoke(id, &current_thread()?)?;
            Ok(json!({"stopped":id}))
        }
        Cmd::Show { id } => db.snapshot(Some(id)),
        Cmd::List {
            root,
            search,
            status,
        } => {
            let root = root.as_deref().map(folder).transpose()?;
            let data = db.snapshot(None)?;
            let query = search.unwrap_or_default().to_lowercase();
            let tasks = data["tasks"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|t| {
                    root.as_ref()
                        .is_none_or(|r| t["root"].as_str().unwrap().eq_ignore_ascii_case(r))
                        && status.is_none_or(|s| t["state"]["status"] == json!(s))
                        && (query.is_empty()
                            || t.to_string().to_lowercase().contains(&query)
                            || data["bindings"].as_array().unwrap().iter().any(|b| {
                                b["task"] == t["id"]
                                    && b["thread_title"]
                                        .as_str()
                                        .is_some_and(|s| s.to_lowercase().contains(&query))
                            })
                            || data["events"].as_array().unwrap().iter().any(|e| {
                                e["task"] == t["id"]
                                    && e.to_string().to_lowercase().contains(&query)
                            }))
                })
                .collect::<Vec<_>>();
            Ok(json!(tasks))
        }
        Cmd::Log { id, fields, .. } => {
            let event = db.update(id, Some(&current_thread()?), fields.event()?)?;
            Ok(json!({"event":event}))
        }
        Cmd::Backfill {
            id,
            json,
            confirmed,
        } => Ok(json!({"added":db.backfill(id,&current_thread()?,read_json(json)?,confirmed)?})),
        Cmd::Attach { id, reference, .. } => db.attach(id, &current_thread()?, &reference),
        Cmd::Open {
            id,
            thread,
            new,
            workspace,
        } => {
            if new {
                start_chat(&db.root(id)?, id, workspace.as_deref())?
            } else {
                let data = db.snapshot(Some(id))?;
                let target = thread
                    .as_deref()
                    .or_else(|| {
                        let links = data["bindings"].as_array()?;
                        data["events"]
                            .as_array()?
                            .iter()
                            .find(|e| {
                                links
                                    .iter()
                                    .any(|b| b["thread"] == e["thread"] && b["revoked"].is_null())
                            })
                            .and_then(|e| e["thread"].as_str())
                            .or_else(|| links.first()?["thread"].as_str())
                    })
                    .context("没有关联对话")?;
                db.has_thread(id, target)?;
                open_chat(target)?;
            }
            Ok(json!({"requested":id}))
        }
        Cmd::Backup => Ok(json!({"backup":db.backup(false)?})),
        Cmd::Export => Ok(json!({"export":db.export()?})),
        _ => unreachable!(),
    }
}
fn main() -> Result<()> {
    let cmd = Cli::parse().command;
    diagnostics::install("cli");
    match cmd {
        Cmd::Agents => println!("{}", include_str!("../AGENTS.md")),
        Cmd::Hook => {
            // Never block the user turn. Neither payload nor prompt is logged.
            if hook().is_err() {
                eprintln!("Timeline 未记录本次活动。")
            }
            println!("{{}}");
        }
        other => {
            let value = execute(other).inspect_err(|e| diagnostics::error("cli", e))?;
            println!("{}", serde_json::to_string_pretty(&value)?);
        }
    }
    Ok(())
}
