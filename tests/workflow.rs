use codex_timeline::*;
use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    process::{Command, Stdio},
};
use tempfile::TempDir;

const A: &str = "00000000-0000-4000-8000-000000000001";
const B: &str = "00000000-0000-4000-8000-000000000002";
const C: &str = "00000000-0000-4000-8000-000000000003";

#[test]
fn thread_titles_are_project_scoped_and_require_consent() -> anyhow::Result<()> {
    let (dir, other) = (TempDir::new()?, TempDir::new()?);
    let mut db = Db::open(dir.path())?;
    let one = db.register(
        Registration {
            thread_title: Some("驱动联调"),
            ..project(&dir, "任务一")
        },
        A,
        true,
    )?;
    assert!(db.name_thread(one, B, "未授权").is_err());
    assert!(db.link(one, B, true, Some(" ")).is_err());
    assert!(db.mine(B)?.is_empty());
    db.link(one, B, true, Some("性能排查"))?;
    let two = db.register(
        Registration {
            thread_title: Some("不覆盖"),
            ..project(&dir, "任务二")
        },
        A,
        true,
    )?;
    let three = db.register(project(&other, "另一个项目"), A, true)?;
    assert_eq!(
        db.snapshot(Some(two))?["bindings"][0]["thread_title"],
        "驱动联调"
    );
    assert!(db.snapshot(Some(three))?["bindings"][0]["thread_title"].is_null());
    let rename = cli(&dir, A).args(["name", "1", "板级调试"]).output()?;
    assert!(rename.status.success());
    assert_eq!(db.mine(A)?[1]["thread_title"], "板级调试");
    assert_eq!(db.mine(B)?[0]["thread_title"], "性能排查");
    assert!(db.mine(A)?[2]["thread_title"].is_null());
    db.revoke(one, A)?;
    assert!(db.name_thread(one, A, "已停用").is_err());
    assert_eq!(db.mine(A)?[0]["thread_title"], "板级调试");
    assert_eq!(
        db.snapshot(Some(two))?["events"].as_array().unwrap().len(),
        1
    );
    Ok(())
}

#[test]
fn existing_database_keeps_history_when_adding_titles() -> anyhow::Result<()> {
    let dir = TempDir::new()?;
    let c = rusqlite::Connection::open(dir.path().join("timeline.db"))?;
    c.execute_batch(include_str!("../src/schema.sql"))?;
    c.execute("INSERT INTO projects VALUES (1,'项目','root','硬件')", [])?;
    c.execute("INSERT INTO tasks(id,project,title,state,created,status_changed) VALUES (1,1,'旧任务','{}','2025-01-01','2025-01-01')",[])?;
    c.execute(
        "INSERT INTO bindings(task,thread,granted) VALUES (1,?1,'2025-01-01')",
        [A],
    )?;
    c.execute("INSERT INTO events(task,thread,at,kind,summary,detail) VALUES (1,?1,'2025-01-01','progress','历史进展','{}')",[A])?;
    drop(c);
    let mut db = Db::open(dir.path())?;
    let before = db.snapshot(None)?;
    assert!(before["bindings"][0]["thread_title"].is_null());
    let color = before["tasks"][0]["color"].as_str().unwrap();
    assert_eq!(color, "0x5276D4");
    db.set_project_color(1, color, "0x010203")?;
    db.name_thread(1, A, "为旧对话补充名称")?;
    let after = Db::open(dir.path())?.snapshot(None)?;
    assert_eq!(after["tasks"][0]["color"], "0x010203");
    assert_eq!(before["events"], after["events"]);
    assert_eq!(after["bindings"][0]["thread_title"], "为旧对话补充名称");
    Ok(())
}

#[test]
fn reviewed_history_is_atomic_and_scoped() -> anyhow::Result<()> {
    let d = TempDir::new()?;
    let mut db = Db::open(d.path())?;
    let id = db.register(project(&d, "补录"), A, true)?;
    let example = || HistoricalEvent {
        at: "2025-10-01T12:00:00+08:00".into(),
        summary: "确认历史结论".into(),
        decision: "使用串口".into(),
    };
    assert!(db.backfill(id, B, vec![example()], true).is_err());
    assert!(db.backfill(id, A, vec![example()], false).is_err());
    assert!(
        db.backfill(
            id,
            A,
            vec![
                example(),
                HistoricalEvent {
                    at: "bad".into(),
                    ..example()
                }
            ],
            true
        )
        .is_err()
    );
    assert_eq!(db.snapshot(None)?["events"].as_array().unwrap().len(), 1);
    assert_eq!(db.backfill(id, A, vec![example()], true)?, 1);
    assert_eq!(db.backfill(id, A, vec![example()], true)?, 0);
    let data = db.snapshot(None)?;
    assert_eq!(data["events"][1]["kind"], "history");
    assert_eq!(data["tasks"][0]["rev"], 0);
    assert_eq!(data["tasks"][0]["state"]["status"], "active");
    Ok(())
}
fn project<'a>(d: &'a TempDir, title: &'a str) -> Registration<'a> {
    Registration {
        root: d.path(),
        project: "测试 / FPGA",
        color: Some("0x123456"),
        title,
        category: "硬件",
        thread_title: None,
    }
}

#[test]
fn color_is_required_once_per_project_and_independent_of_events() -> anyhow::Result<()> {
    let first = TempDir::new()?;
    let other = TempDir::new()?;
    let mut db = Db::open(first.path())?;
    for color in [
        None,
        Some(""),
        Some("0x123"),
        Some("#334455"),
        Some("123456"),
        Some("0x11223344"),
        Some("0x12G456"),
        Some("RGB(0xFFFFFF"),
        Some("0x中文"),
    ] {
        assert!(
            db.register(
                Registration {
                    color,
                    ..project(&first, "测试")
                },
                A,
                true
            )
            .is_err()
        );
    }
    assert!(db.mine(A)?.is_empty());
    let one = db.register(
        Registration {
            color: Some("RGB(0x00abcd)"),
            ..project(&first, "甲")
        },
        A,
        true,
    )?;
    let two = db.register(
        Registration {
            color: None,
            ..project(&first, "乙")
        },
        B,
        true,
    )?;
    let three = db.register(
        Registration {
            color: Some("0x00ABCD"),
            ..project(&other, "甲")
        },
        A,
        true,
    )?;
    assert!(db.register(project(&first, "错误覆盖"), A, true).is_err());
    let before = db.snapshot(None)?;
    let pid = db.snapshot(Some(one))?["tasks"][0]["project_id"]
        .as_i64()
        .unwrap();
    assert_eq!(db.snapshot(Some(two))?["tasks"][0]["project_id"], pid);
    assert_ne!(db.snapshot(Some(three))?["tasks"][0]["project_id"], pid);
    assert_eq!(before["tasks"].as_array().unwrap().len(), 3);
    assert!(
        before["tasks"]
            .as_array()
            .unwrap()
            .iter()
            .all(|t| t["color"] == "0x00ABCD")
    );
    assert!(db.set_project_color(pid, "0x00ABCD", "0xFFFFFF;").is_err());
    db.set_project_color(pid, "0x00ABCD", "0x000000")?;
    assert!(db.set_project_color(pid, "0x00ABCD", "0x111111").is_err());
    db.set_project_color(pid, "0x000000", "0xffffff")?;
    let db = Db::open(first.path())?;
    assert_eq!(db.mine(B)?[0]["color"], "0xFFFFFF");
    assert_eq!(db.snapshot(Some(one))?["tasks"][0]["color"], "0xFFFFFF");
    assert_eq!(db.snapshot(Some(three))?["tasks"][0]["color"], "0x00ABCD");
    let after = db.snapshot(None)?;
    assert_eq!(before["bindings"], after["bindings"]);
    assert_eq!(before["events"], after["events"]);
    assert!(
        after["tasks"]
            .as_array()
            .unwrap()
            .iter()
            .all(|t| t["rev"] == 0)
    );
    Ok(())
}
fn item(text: &str) -> Update {
    Update {
        summary: text.into(),
        ..Default::default()
    }
}
fn cli(d: &TempDir, thread: &str) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_progress"));
    cmd.env("TIMELINE_HOME", d.path())
        .env("CODEX_THREAD_ID", thread);
    cmd
}

#[test]
fn pairwise_consent_and_revocation() -> anyhow::Result<()> {
    let d = TempDir::new()?;
    let mut db = Db::open(d.path())?;
    assert!(db.register(project(&d, "One"), A, false).is_err());
    assert!(db.register(project(&d, "One"), "foo", true).is_err());
    assert_eq!(db.snapshot(None)?["tasks"], json!([]));
    let id = db.register(project(&d, "One"), A, true)?;
    assert_eq!(id, db.register(project(&d, "One"), A, true)?);
    assert_eq!(db.snapshot(None)?["events"].as_array().unwrap().len(), 1);
    assert!(db.link(id, B, false, None).is_err());
    assert!(db.update(id, Some(B), item("reject")).is_err());
    assert_eq!(db.activity(B, d.path(), "1", "Stop")?, 0);
    db.link(id, B, true, None)?;
    let two = db.register(project(&d, "Two"), A, true)?;
    assert!(db.update(two, Some(B), item("reject")).is_err());
    db.revoke(id, A)?;
    assert!(db.update(id, Some(A), item("reject")).is_err());
    assert!(db.attach(id, A, "HEAD").is_err());
    assert_eq!(db.activity(A, d.path(), "1", "Stop")?, 1);
    assert!(
        db.snapshot(Some(id))?["bindings"]
            .as_array()
            .unwrap()
            .iter()
            .all(|b| b["activity"].is_null())
    );
    db.update(two, Some(A), item("ok"))?;
    db.update(id, Some(B), item("ok"))?;
    assert!(db.mine(C)?.is_empty());
    db.link(id, A, true, None)?;
    assert!(db.update(id, Some(A), item("ok")).is_ok());
    assert!(!db.snapshot(None)?.to_string().contains("reject"));
    Ok(())
}

#[test]
fn active_vs_progress_and_state() -> anyhow::Result<()> {
    let d = TempDir::new()?;
    let mut db = Db::open(d.path())?;
    let id = db.register(project(&d, "项目一"), A, true)?;
    assert_eq!(db.activity(A, d.path(), "input1", "Stop")?, 1);
    assert_eq!(db.activity(A, d.path(), "input1", "Stop")?, 0);
    assert_eq!(
        db.activity(A, d.path().parent().unwrap(), "input2", "Interrupt")?,
        0
    );
    assert_eq!(db.activity(A, d.path(), "input3", "Interrupt")?, 1);
    assert!(db.snapshot(None)?["tasks"][0]["progress"].is_null());
    fs::write(d.path().join("笔记.md"), "hello")?;
    assert!(
        db.update(
            id,
            Some(A),
            Update {
                files: vec!["../out.md".into()],
                ..item("x")
            }
        )
        .is_err()
    );
    db.update(
        id,
        Some(A),
        Update {
            next: Some("验证".into()),
            files: vec!["笔记.md".into()],
            ..item("定位")
        },
    )?;
    let first = db.snapshot(None)?["tasks"][0].clone();
    assert!(first["file"].is_string());
    let mut wait = Update {
        kind: Kind::Status,
        status: Some(Status::Waiting),
        ..item("等待测试")
    };
    assert!(db.update(id, Some(A), wait).is_err());
    wait = Update {
        kind: Kind::Status,
        status: Some(Status::Waiting),
        reason: Some("板卡".into()),
        resume: Some("到货".into()),
        follow_up: Some("2027-02-28".into()),
        rev: Some(1),
        ..item("等待")
    };
    db.update(id, Some(A), wait)?;
    db.update(
        id,
        None,
        Update {
            kind: Kind::Status,
            status: Some(Status::Ready),
            ..item("收到反馈")
        },
    )?;
    let body = db.snapshot(None)?;
    let now = &body["tasks"][0];
    assert_eq!(now["progress"], first["progress"]);
    assert_eq!(now["state"]["next"], "验证");
    assert_eq!(now["state"]["follow_up"], "");
    assert_eq!(body["events"][1]["detail"]["state"]["reason"], "板卡");
    let copy = db.backup(false)?;
    let saved = rusqlite::Connection::open(copy)?;
    assert_eq!(
        saved.query_row("PRAGMA integrity_check", [], |r| r.get::<_, String>(0))?,
        "ok"
    );
    assert_eq!(
        saved.query_row("SELECT count(*) FROM events", [], |r| r.get::<_, i64>(0))?,
        4
    );
    assert_eq!(
        serde_json::from_slice::<Value>(&fs::read(db.export()?)?)?,
        body
    );
    Ok(())
}

#[test]
fn cli_consent_and_hook_minimization() -> anyhow::Result<()> {
    let d = TempDir::new()?;
    assert!(
        !cli(&d, A)
            .args(["register", "--project", "Alpha", "--task", "测试", "--root"])
            .arg(d.path())
            .output()?
            .status
            .success()
    );
    assert!(!d.path().join("timeline.db").exists());
    let missing = cli(&d, A)
        .args([
            "register",
            "--project",
            "Alpha",
            "--task",
            "测试",
            "--consent",
            "--root",
        ])
        .arg(d.path())
        .output()?;
    assert!(!missing.status.success());
    assert!(String::from_utf8_lossy(&missing.stderr).contains("--color"));
    let run = cli(&d, A)
        .args([
            "register",
            "--project",
            "Alpha",
            "--color",
            "0x0055AA",
            "--task",
            "测试",
            "--consent",
            "--root",
        ])
        .arg(d.path())
        .output()?;
    assert!(run.status.success());
    let hook = |thread: &str| {
        let mut c = cli(&d, thread)
            .arg("hook")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        write!(c.stdin.take().unwrap(),"{}",json!({"hook_event_name":"Stop","session_id":thread,"turn_id":"turn","cwd":d.path(),"last_assistant_message":"PRIVATE_PAYLOAD"})).unwrap();
        let output = c.wait_with_output().unwrap();
        assert!(output.status.success());
        assert_eq!(
            serde_json::from_slice::<Value>(&output.stdout).unwrap(),
            json!({})
        );
    };
    hook(B);
    let db = Db::open(d.path())?;
    assert!(db.snapshot(None)?["bindings"][0]["activity"].is_null());
    hook(A);
    let data = db.snapshot(None)?;
    assert!(data["bindings"][0]["activity"].is_string());
    // Consent to a binding and hook activity never confirm a milestone.
    assert_eq!(data["events"].as_array().unwrap().len(), 1);
    assert_eq!(data["events"][0]["kind"], "join");
    for args in [
        ["log", "1", "--summary", "no milestone"],
        ["log", "1", "--json", "-"],
    ] {
        let output = cli(&d, A).args(args).output()?;
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).contains("--confirmed"));
    }
    assert_eq!(db.snapshot(None)?, data);
    assert!(!data.to_string().contains("PRIVATE_PAYLOAD") && !data.to_string().contains(B));
    assert!(
        !cli(&d, B)
            .args(["log", "1", "--confirmed", "--summary", "no consent"])
            .output()?
            .status
            .success()
    );
    let mut c = cli(&d, A)
        .args(["log", "1", "--confirmed", "--json", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    write!(
        c.stdin.take().unwrap(),
        "{}",
        json!({"summary":"由管道写入","kind":"decision","decision":"Rust","rev":0})
    )?;
    assert!(c.wait_with_output()?.status.success());
    let list = cli(&d, A).args(["list", "--search", "Rust"]).output()?;
    assert_eq!(serde_json::from_slice::<Value>(&list.stdout)?[0]["id"], 1);
    assert!(cli(&d, A).args(["stop", "1"]).output()?.status.success());
    let before = db.snapshot(None)?;
    hook(A);
    assert_eq!(db.snapshot(None)?, before);
    Ok(())
}

#[test]
fn simultaneous_writes_and_conflicts() -> anyhow::Result<()> {
    let d = TempDir::new()?;
    let mut db = Db::open(d.path())?;
    let id = db.register(project(&d, "并行"), A, true)?;
    db.link(id, B, true, None)?;
    let mut children = Vec::new();
    for i in 0..12 {
        children.push(
            cli(&d, if i % 2 == 0 { A } else { B })
                .args(["log", "1", "--confirmed", "--summary", &format!("进度{i}")])
                .stdout(Stdio::null())
                .spawn()?,
        );
    }
    for mut child in children {
        assert!(child.wait()?.success());
    }
    assert_eq!(db.snapshot(None)?["events"].as_array().unwrap().len(), 14);
    assert!(
        db.update(
            id,
            Some(A),
            Update {
                rev: Some(0),
                ..item("过期编辑")
            }
        )
        .is_err()
    );
    assert_eq!(db.snapshot(None)?["tasks"][0]["rev"], 12);
    Ok(())
}

#[test]
fn move_round_trip_keeps_wal_history_cli_and_hook() -> anyhow::Result<()> {
    let d = TempDir::new()?;
    let base = d.path();
    let mut settings = Settings::load(base)?;
    let mut db = Db::open(base)?;
    let id = db.register(
        Registration {
            thread_title: Some("记录"),
            ..project(&d, "第一项")
        },
        A,
        true,
    )?;
    db.update(id, Some(A), item("WAL in progress"))?;
    let dest = base.join("目标 目录");
    fs::create_dir(&dest)?;
    fs::write(dest.join("unrelated"), "other")?;
    let before = db.snapshot(None)?;
    {
        let (_guard, _) = active_dir(base)?;
        assert!(settings.migrate(base, &mut db, &dest).is_err());
    }
    fs::write(dest.join("timeline.db"), "foreign")?;
    assert!(settings.migrate(base, &mut db, &dest).is_err());
    assert_eq!(fs::read_to_string(dest.join("timeline.db"))?, "foreign");
    fs::remove_file(dest.join("timeline.db"))?;
    assert_eq!(db.snapshot(None)?, before);
    let backup = settings.migrate(base, &mut db, &dest)?;
    assert!(backup.is_file());
    assert!(!base.join("timeline.db").exists());
    assert_eq!(db.snapshot(None)?, before);
    let write = cli(&d, A)
        .args([
            "log",
            "1",
            "--confirmed",
            "--summary",
            "到达新库",
            "--rev",
            "1",
        ])
        .output()?;
    assert!(
        write.status.success(),
        "{}",
        String::from_utf8_lossy(&write.stderr)
    );
    let mut hook = cli(&d, A)
        .arg("hook")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()?;
    write!(
        hook.stdin.take().unwrap(),
        "{}",
        json!({"hook_event_name":"Stop","session_id":A,"turn_id":"new","cwd":base})
    )?;
    assert!(hook.wait()?.success());
    let after = db.snapshot(None)?;
    assert!(after["bindings"][0]["activity"].is_string());
    assert_eq!(after["tasks"][0]["rev"], 2);
    assert!(!base.join("timeline.db").exists());
    let mut loaded = Settings::load(base)?;
    assert_eq!(loaded.data_dir(base)?.canonicalize()?, dest.canonicalize()?);
    loaded.migrate(base, &mut db, base)?;
    assert_eq!(db.snapshot(None)?, after);
    assert_eq!(fs::read_to_string(dest.join("unrelated"))?, "other");
    assert!(!dest.join("timeline.db").exists());
    drop(db);
    fs::rename(base.join("timeline.db"), base.join("offline.db"))?;
    assert!(!cli(&d, A).args(["show", "1"]).output()?.status.success());
    assert!(!base.join("timeline.db").exists());
    Ok(())
}

#[test]
fn clear_requires_current_code_stable_data_and_successful_backup() -> anyhow::Result<()> {
    let d = TempDir::new()?;
    let base = d.path();
    let mut db = Db::open(base)?;
    let id = db.register(
        Registration {
            thread_title: Some("别名"),
            ..project(&d, "测试")
        },
        A,
        true,
    )?;
    let challenge = db.begin_clear()?;
    assert!(db.clear_verified(base, challenge, "").is_err());
    let challenge = db.begin_clear()?;
    let code = challenge.code.clone();
    Db::open(base)?.update(id, Some(A), item("new"))?;
    assert!(db.clear_verified(base, challenge, &code).is_err());
    fs::write(base.join("backups"), "conflict")?;
    let challenge = db.begin_clear()?;
    let code = challenge.code.clone();
    assert!(db.clear_verified(base, challenge, &code).is_err());
    fs::remove_file(base.join("backups"))?;
    assert_eq!(db.mine(A)?.len(), 1);
    let challenge = db.begin_clear()?;
    let code = challenge.code.clone();
    assert_eq!(code.len(), 6);
    let backup = db.clear_verified(base, challenge, &code)?;
    assert_eq!(
        db.snapshot(None)?,
        json!({"tasks":[],"events":[],"bindings":[],"version":1})
    );
    let old = rusqlite::Connection::open(backup)?;
    for table in ["projects", "tasks", "bindings", "events", "thread_titles"] {
        assert!(
            old.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r
                .get::<_, i64>(0))?
                > 0
        );
    }
    assert!(db.mine(A)?.is_empty());
    assert!(db.update(id, Some(A), item("拒绝")).is_err());
    Ok(())
}

#[test]
fn settings_and_diagnostics_are_private_and_persistent() -> anyhow::Result<()> {
    let d = TempDir::new()?;
    let mut s = Settings::load(d.path())?;
    assert!(!s.tray);
    assert_eq!(s.zoom, 100);
    let logs = d.path().join("诊断");
    fs::create_dir(&logs)?;
    s.set_logs(&logs)?;
    s.tray = true;
    s.zoom = 130;
    s.save(d.path())?;
    let read = Settings::load(d.path())?;
    assert!(read.tray);
    assert_eq!(read.zoom, 130);
    assert_eq!(read.log_dir(d.path()).canonicalize()?, logs.canonicalize()?);
    let err = cli(&d, A)
        .args(["log", "123", "--confirmed", "--summary", "CONFIDENTIAL"])
        .output()?;
    assert!(!err.status.success());
    let log = fs::read_to_string(fs::read_dir(logs)?.next().unwrap()?.path())?;
    assert!(log.contains("INFO") && log.contains("ERROR") && log.contains("cli"));
    assert!(!log.contains("CONFIDENTIAL") && !log.contains(A));
    fs::write(d.path().join("settings.json"), "{")?;
    assert!(Settings::load(d.path()).is_err());
    Ok(())
}
