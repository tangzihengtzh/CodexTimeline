use super::*;
use anyhow::bail;
use chrono::DateTime;
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use serde_json::{Value, json};
use std::{fs, time::Duration};

pub struct Db {
    pub(crate) c: Connection,
    pub dir: PathBuf,
}

pub struct Registration<'a> {
    pub project: &'a str,
    pub color: Option<&'a str>,
    pub title: &'a str,
    pub root: &'a Path,
    pub category: &'a str,
    pub thread_title: Option<&'a str>,
}

fn project_color(raw: &str) -> Result<String> {
    let upper = raw.trim().to_ascii_uppercase();
    let hex = upper
        .strip_prefix("RGB(")
        .and_then(|v| v.strip_suffix(')'))
        .unwrap_or(&upper)
        .strip_prefix("0X")
        .unwrap_or_default();
    ensure!(
        hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()),
        "项目颜色须使用六位 RGB，例如 0x123456"
    );
    Ok(format!("0x{hex}"))
}

// Additive migration for v0.1–0.4 databases. Recheck under the write lock in
// case another process (e.g. a CLI registration) upgraded the same file first.
fn install_project_colors(c: &mut Connection) -> Result<()> {
    fn installed(c: &Connection) -> rusqlite::Result<bool> {
        c.query_row(
            "SELECT EXISTS(SELECT 1 FROM pragma_table_info('projects') WHERE name='color')",
            [],
            |r| r.get(0),
        )
    }
    if !installed(c)? {
        let tx = c.transaction_with_behavior(TransactionBehavior::Immediate)?;
        if !installed(&tx)? {
            tx.execute_batch(
                "ALTER TABLE projects ADD COLUMN color TEXT NOT NULL DEFAULT '0x5276D4'
                 CHECK(color GLOB '0x[0-9A-F][0-9A-F][0-9A-F][0-9A-F][0-9A-F][0-9A-F]');
                 UPDATE projects SET color=CASE (id-1)%8
                     WHEN 1 THEN '0x0E9F86' WHEN 2 THEN '0xDD842C' WHEN 3 THEN '0x9160CE'
                     WHEN 4 THEN '0xDA5675' WHEN 5 THEN '0x188EBA' WHEN 6 THEN '0x759638'
                     WHEN 7 THEN '0xB66B4C' ELSE '0x5276D4' END;",
            )?;
        }
        tx.commit()?;
    }
    Ok(())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HistoricalEvent {
    pub at: String,
    pub summary: String,
    #[serde(default)]
    pub decision: String,
}
fn rows(c: &Connection, sql: &str, id: Option<i64>) -> Result<Vec<Value>> {
    let mut stmt = c.prepare(sql)?;
    let mut query = stmt.query([id])?;
    let mut all = Vec::new();
    while let Some(row) = query.next()? {
        all.push(serde_json::from_str(&row.get::<_, String>(0)?)?);
    }
    Ok(all)
}

fn bind(c: &Connection, id: i64, thread: &str, label: Option<&str>) -> Result<()> {
    validate_thread(thread)?;
    let at = now();
    let n = c.execute(
        "INSERT INTO bindings(task,thread,granted) VALUES (?1,?2,?3)
        ON CONFLICT(task,thread) DO UPDATE SET granted=excluded.granted, revoked=NULL
        WHERE revoked IS NOT NULL",
        params![id, thread, at],
    )?;
    if n > 0 {
        c.execute("INSERT INTO events(task,thread,at,kind,summary,detail) VALUES (?,?,?,'join','已授权此对话参与该任务','{}')",params![id,thread,at])?;
    }
    if let Some(title) = label {
        save_title(c, id, thread, title, false)?;
    }
    Ok(())
}

fn save_title(c: &Connection, id: i64, thread: &str, title: &str, replace: bool) -> Result<()> {
    require_binding(c, id, thread)?;
    required(title, 100)?;
    ensure!(!title.contains(['\r', '\n']), "对话标题须为单行");
    c.execute(
        "INSERT INTO thread_titles(project,thread,title)
        SELECT project,?2,?3 FROM tasks WHERE id=?1
        ON CONFLICT(project,thread) DO UPDATE SET title=excluded.title WHERE ?4",
        params![id, thread, title.trim(), replace],
    )?;
    Ok(())
}

fn require_binding(c: &Connection, id: i64, thread: &str) -> Result<()> {
    ensure!(
        c.query_row(
            "SELECT EXISTS(SELECT 1 FROM bindings WHERE task=? AND thread=? AND revoked IS NULL)",
            params![id, thread],
            |r| r.get::<_, bool>(0)
        )?,
        "此任务尚未授权当前对话或已停止登记"
    );
    Ok(())
}

impl Db {
    pub fn open(dir: &Path) -> Result<Self> {
        fs::create_dir_all(dir)?;
        let mut c = Connection::open(dir.join("timeline.db"))?;
        c.busy_timeout(Duration::from_secs(10))?;
        c.pragma_update(None, "foreign_keys", "ON")?;
        c.pragma_update(None, "journal_mode", "WAL")?;
        match c.pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0))? {
            0 => c.execute_batch(include_str!("schema.sql"))?,
            1 => (),
            _ => bail!("数据库版本高于本软件，请更新软件"),
        }
        // Additive extension: v0.1 clients can still use the original tables.
        c.execute_batch(
            "CREATE TABLE IF NOT EXISTS thread_titles(
            project INTEGER NOT NULL REFERENCES projects(id),
            thread TEXT NOT NULL,
            title TEXT NOT NULL,
            PRIMARY KEY(project,thread))",
        )?;
        install_project_colors(&mut c)?;
        Ok(Self { c, dir: dir.into() })
    }
    pub fn register(&mut self, a: Registration<'_>, thread: &str, consent: bool) -> Result<i64> {
        ensure!(consent, "须由用户明确同意后登记");
        let root = folder(a.root)?;
        required(a.project, 100)?;
        required(a.title, 140)?;
        ensure!(a.category.chars().count() <= 50, "分类名称过长");
        let tx = self
            .c
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let color = a.color.map(project_color).transpose()?;
        let existing = tx
            .query_row(
                "SELECT id,name,color FROM projects WHERE root=?",
                [&root],
                |r| {
                    Ok((
                        r.get::<_, i64>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                    ))
                },
            )
            .optional()?;
        let project = if let Some((id, name, saved)) = existing {
            ensure!(
                name == a.project.trim(),
                "此目录已经登记为「{name}」，请沿用项目名"
            );
            ensure!(
                color.is_none_or(|c| c == saved),
                "该项目的颜色为 {saved}，请沿用项目颜色或在项目库修改"
            );
            id
        } else {
            let color = color.context("新项目必须指定 RGB 颜色，例如 --color '0x123456'")?;
            tx.execute(
                "INSERT INTO projects(name,root,category,color) VALUES (?,?,?,?)",
                params![a.project.trim(), root, a.category.trim(), color],
            )?;
            tx.last_insert_rowid()
        };
        let at = now();
        tx.execute("INSERT OR IGNORE INTO tasks(project,title,state,created,status_changed) VALUES (?1,?2,?3,?4,?4)",params![project,a.title.trim(),serde_json::to_string(&State::default())?,at])?;
        let id = tx.query_row(
            "SELECT id FROM tasks WHERE project=? AND title=?",
            params![project, a.title.trim()],
            |r| r.get(0),
        )?;
        bind(&tx, id, thread, a.thread_title)?;
        tx.commit()?;
        Ok(id)
    }
    pub fn set_project_color(&self, project: i64, previous: &str, color: &str) -> Result<()> {
        let color = project_color(color)?;
        let changed = self.c.execute(
            "UPDATE projects SET color=?1 WHERE id=?2 AND color=?3",
            params![color, project, previous],
        )?;
        ensure!(changed == 1, "项目或颜色已变化，请刷新后重试");
        Ok(())
    }
    pub fn link(
        &mut self,
        id: i64,
        thread: &str,
        consent: bool,
        title: Option<&str>,
    ) -> Result<()> {
        ensure!(consent, "须由用户明确同意后关联");
        let tx = self
            .c
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        bind(&tx, id, thread, title)?;
        tx.commit()?;
        Ok(())
    }
    pub fn name_thread(&mut self, id: i64, thread: &str, title: &str) -> Result<()> {
        let tx = self
            .c
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        save_title(&tx, id, thread, title, true)?;
        tx.commit()?;
        Ok(())
    }
    pub fn revoke(&mut self, id: i64, thread: &str) -> Result<()> {
        let tx = self
            .c
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        require_binding(&tx, id, thread)?;
        let at = now();
        tx.execute(
            "UPDATE bindings SET revoked=? WHERE task=? AND thread=?",
            params![at, id, thread],
        )?;
        tx.execute("INSERT INTO events(task,thread,at,kind,summary,detail) VALUES (?,?,?,'leave','停止此对话的监测，保留历史','{}')",params![id,thread,at])?;
        tx.commit()?;
        Ok(())
    }
    pub fn mine(&self, thread: &str) -> Result<Vec<Value>> {
        validate_thread(thread)?;
        let mut stmt=self.c.prepare("SELECT t.id,p.name,p.root,t.title,b.revoked,t.rev,n.title,p.id,p.color FROM bindings b JOIN tasks t ON b.task=t.id JOIN projects p ON t.project=p.id LEFT JOIN thread_titles n ON n.project=p.id AND n.thread=b.thread WHERE b.thread=? ORDER BY t.id")?;
        let rs=stmt.query_map([thread],|r|Ok(json!({"id":r.get::<_,i64>(0)?,"project":r.get::<_,String>(1)?,"root":r.get::<_,String>(2)?,"title":r.get::<_,String>(3)?,"stopped":r.get::<_,Option<String>>(4)?.is_some(),"rev":r.get::<_,i64>(5)?,"thread_title":r.get::<_,Option<String>>(6)?,"project_id":r.get::<_,i64>(7)?,"color":r.get::<_,String>(8)?})))?;
        Ok(rs.collect::<Result<Vec<_>, _>>()?)
    }
    pub fn root(&self, id: i64) -> Result<String> {
        self.c
            .query_row(
                "SELECT root FROM projects JOIN tasks ON project=projects.id WHERE tasks.id=?",
                [id],
                |r| r.get(0),
            )
            .context("没有此任务")
    }
    pub fn has_thread(&self, id: i64, thread: &str) -> Result<()> {
        validate_thread(thread)?;
        ensure!(
            self.c.query_row(
                "SELECT EXISTS(SELECT 1 FROM bindings WHERE task=? AND thread=?)",
                params![id, thread],
                |r| r.get::<_, bool>(0)
            )?,
            "对话与该任务未关联"
        );
        Ok(())
    }
    // A hook may only update the activity of a previously opted-in pair.
    pub fn activity(&self, thread: &str, cwd: &Path, turn: &str, kind: &str) -> Result<usize> {
        validate_thread(thread)?;
        ensure!(
            matches!(kind, "Stop" | "Interrupt") && !turn.is_empty() && turn.len() <= 128,
            "无效活动"
        );
        let cwd = folder(cwd)?;
        let mut count = 0;
        for row in self.mine(thread)? {
            let root = row["root"].as_str().unwrap();
            if row["stopped"] == true || !Path::new(&cwd).starts_with(root) {
                continue;
            }
            count+=self.c.execute("UPDATE bindings SET activity=?1,activity_kind=?2,last_turn=?3
                WHERE task=?4 AND thread=?5 AND revoked IS NULL AND (last_turn IS NOT ?3 OR activity_kind IS NOT ?2)",
                params![now(),kind,turn,row["id"].as_i64(),thread])?;
        }
        Ok(count)
    }
    pub fn update(&mut self, id: i64, thread: Option<&str>, e: Update) -> Result<i64> {
        if let Some(t) = thread {
            require_binding(&self.c, id, t)?;
        }
        let root = self.root(id)?;
        let base = (!e.files.is_empty())
            .then(|| Path::new(&root).canonicalize())
            .transpose()?;
        let mtimes = e
            .files
            .iter()
            .map(|name| {
                ensure!(
                    Path::new(name).components().all(|part| matches!(
                        part,
                        std::path::Component::Normal(_) | std::path::Component::CurDir
                    )),
                    "关联文件必须位于项目内"
                );
                let path = Path::new(&root)
                    .join(name)
                    .canonicalize()
                    .context("无法核对关联文件")?;
                ensure!(
                    path.starts_with(base.as_ref().unwrap()) && path.is_file(),
                    "只能关联项目内的相对文件路径"
                );
                Ok(DateTime::<Local>::from(path.metadata()?.modified()?)
                    .to_rfc3339_opts(chrono::SecondsFormat::Millis, false))
            })
            .collect::<Result<Vec<_>>>()?;
        let tx = self
            .c
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        if let Some(t) = thread {
            require_binding(&tx, id, t)?;
        }
        let (raw, rev): (String, i64) =
            tx.query_row("SELECT state,rev FROM tasks WHERE id=?", [id], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })?;
        ensure!(
            e.rev.is_none_or(|v| v == rev),
            "另一处已更新，请刷新核对后再保存"
        );
        let mut state: State = serde_json::from_str(&raw)?;
        let old = state.status;
        state.apply(&e)?;
        let at = now();
        let is_progress = matches!(e.kind, Kind::Progress | Kind::Decision);
        let detail = json!({"state":state,"decision":e.decision,"files":e.files,"status_changed":old!=state.status});
        let kind = serde_json::to_value(e.kind)?;
        tx.execute(
            "INSERT INTO events(task,thread,at,kind,summary,detail) VALUES (?,?,?,?,?,?)",
            params![
                id,
                thread,
                at,
                kind.as_str(),
                e.summary.trim(),
                detail.to_string()
            ],
        )?;
        let event = tx.last_insert_rowid();
        tx.execute("UPDATE tasks SET state=?1,rev=rev+1,
            status_changed=CASE WHEN ?2 THEN ?3 ELSE status_changed END,
            last_progress=CASE WHEN ?4 THEN ?3 ELSE last_progress END,
            last_file_change=CASE WHEN ?5>coalesce(last_file_change,'') THEN ?5 ELSE last_file_change END WHERE id=?6",
            params![serde_json::to_string(&state)?,old!=state.status,at,is_progress,mtimes.iter().max(),id])?;
        tx.commit()?;
        Ok(event)
    }

    /// Import only explicitly reviewed summaries from this binding. Never infer current state.
    pub fn backfill(
        &mut self,
        id: i64,
        thread: &str,
        events: Vec<HistoricalEvent>,
        confirmed: bool,
    ) -> Result<usize> {
        ensure!(confirmed, "仅允许补录经用户确认的历史摘要");
        ensure!((1..=500).contains(&events.len()), "每次补录 1 到 500 条");
        let tx = self
            .c
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        require_binding(&tx, id, thread)?;
        let mut added = 0;
        for e in events {
            required(&e.summary, 4000)?;
            ensure!(e.decision.chars().count() <= 4000, "决策过长");
            let time = DateTime::parse_from_rfc3339(&e.at)?.with_timezone(&Local);
            ensure!(time <= Local::now(), "历史事件不能晚于现在");
            let at = time.to_rfc3339_opts(chrono::SecondsFormat::Millis, false);
            let detail = json!({"decision":e.decision,"source":"reviewed"}).to_string();
            let n=tx.execute("INSERT INTO events(task,thread,at,kind,summary,detail)
                SELECT ?1,?2,?3,'history',?4,?5 WHERE NOT EXISTS(
                    SELECT 1 FROM events WHERE task=?1 AND thread=?2 AND at=?3 AND kind='history' AND summary=?4 AND detail=?5)",
                params![id,thread,at,e.summary.trim(),detail])?;
            if n > 0 {
                tx.execute(
                    "UPDATE tasks SET last_progress=max(coalesce(last_progress,''),?1) WHERE id=?2",
                    params![at, id],
                )?;
                added += n;
            }
        }
        tx.commit()?;
        Ok(added)
    }
    pub fn attach(&mut self, id: i64, thread: &str, reference: &str) -> Result<Value> {
        require_binding(&self.c, id, thread)?;
        let proof = verified_commit(&self.root(id)?, thread, reference)?;
        let tx = self
            .c
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        require_binding(&tx, id, thread)?;
        let count = tx.execute(
            "INSERT INTO events(task,thread,at,kind,summary,detail,signature,oid)
            VALUES (?,?,?,'commit',?,'{}',?,?) ON CONFLICT(task,signature) DO NOTHING",
            params![
                id,
                thread,
                proof.at,
                proof.subject,
                proof.signature,
                proof.oid
            ],
        )?;
        if count == 1 {
            tx.execute("UPDATE tasks SET last_commit=max(coalesce(last_commit,''),?1),last_progress=max(coalesce(last_progress,''),?1) WHERE id=?2",params![proof.at,id])?;
        }
        tx.commit()?;
        Ok(json!({"commit":proof.oid,"signature":proof.signature,"added":count==1}))
    }
    pub fn version(&self) -> Result<i64> {
        Ok(self
            .c
            .pragma_query_value(None, "data_version", |r| r.get(0))?)
    }
    pub fn snapshot(&self, id: Option<i64>) -> Result<Value> {
        let tx = self.c.unchecked_transaction()?;
        let tasks=rows(&tx,"SELECT json_object('id',t.id,'title',t.title,'project_id',p.id,'project',p.name,'color',p.color,'category',p.category,'root',p.root,
            'state',json(t.state),'rev',t.rev,'created',t.created,'progress',t.last_progress,'file',t.last_file_change,'commit',t.last_commit,
            'changed',t.status_changed) FROM tasks t JOIN projects p ON t.project=p.id WHERE ?1 IS NULL OR t.id=?1 ORDER BY coalesce(t.last_progress,t.created) DESC,t.id DESC",id)?;
        ensure!(id.is_none() || !tasks.is_empty(), "找不到任务");
        let bindings=rows(&tx,"SELECT json_object('task',b.task,'thread',b.thread,'thread_title',n.title,'granted',b.granted,'revoked',b.revoked,'activity',b.activity,'activity_kind',b.activity_kind)
            FROM bindings b JOIN tasks t ON t.id=b.task LEFT JOIN thread_titles n ON n.project=t.project AND n.thread=b.thread
            WHERE ?1 IS NULL OR b.task=?1 ORDER BY b.granted DESC",id)?;
        let events=rows(&tx,"SELECT json_object('id',id,'task',task,'thread',thread,'at',at,'kind',kind,'summary',summary,'detail',json(detail),'signature',signature,'commit',oid)
            FROM events WHERE ?1 IS NULL OR task=?1 ORDER BY at DESC,id DESC",id)?;
        tx.commit()?;
        Ok(json!({"version":1,"tasks":tasks,"bindings":bindings,"events":events}))
    }
    pub fn backup(&self, daily: bool) -> Result<PathBuf> {
        let dir = self.dir.join("backups");
        fs::create_dir_all(&dir)?;
        let date = Local::now()
            .format(if daily {
                "daily-%Y-%m-%d"
            } else {
                "snapshot-%Y%m%d-%H%M%S-%3f"
            })
            .to_string();
        let dest = dir.join(format!("{date}.db"));
        if daily && dest.exists() {
            return Ok(dest);
        }
        self.checked_copy(&dest)?;
        Ok(dest)
    }
    pub fn export(&self) -> Result<PathBuf> {
        let dir = self.dir.join("exports");
        fs::create_dir_all(&dir)?;
        let path = dir.join(format!(
            "timeline-{}.json",
            Local::now().format("%Y%m%d-%H%M%S-%3f")
        ));
        fs::write(&path, serde_json::to_vec_pretty(&self.snapshot(None)?)?)?;
        Ok(path)
    }
}
