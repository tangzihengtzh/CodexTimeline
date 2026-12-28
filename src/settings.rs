use crate::{Db, folder};
use anyhow::{Context, Result, ensure};
use rusqlite::{Connection, TransactionBehavior};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use tempfile::NamedTempFile;

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub tray: bool,
    pub zoom: u16,
    database: Option<PathBuf>,
    logs: Option<PathBuf>,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            tray: false,
            zoom: 100,
            database: None,
            logs: None,
        }
    }
}

fn local_directory(path: &Path) -> Result<PathBuf> {
    ensure!(path.is_absolute() && path.is_dir(), "请选择有效的本地目录");
    let dir = folder(path)?;
    #[cfg(windows)]
    {
        use windows_sys::Win32::Storage::FileSystem::GetDriveTypeW;
        let drive: Vec<u16> = dir.encode_utf16().take(3).chain([0]).collect();
        // DRIVE_REMOVABLE / DRIVE_FIXED / DRIVE_RAMDISK
        ensure!(
            matches!(unsafe { GetDriveTypeW(drive.as_ptr()) }, 2 | 3 | 6),
            "请选择本地磁盘上的目录"
        );
    }
    Ok(dir.into())
}

// Acquire before reading settings and hold through the last SQLite operation. A writer
// that arrives while the desktop is moving the database must observe the new path.
fn gate(base: &Path) -> Result<File> {
    fs::create_dir_all(base)?;
    Ok(File::options()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(base.join("data.lock"))?)
}
pub fn active_dir(base: &Path) -> Result<(File, PathBuf)> {
    let file = gate(base)?;
    file.lock_shared()?;
    let dir = Settings::load(base)?.data_dir(base)?;
    Ok((file, dir))
}
fn exclusive(base: &Path, db: &Db) -> Result<File> {
    let file = gate(base)?;
    file.try_lock()
        .context("有其他进度操作正在进行，请稍后再试")?;
    let current = Settings::load(base)?.data_dir(base)?;
    ensure!(
        current.canonicalize()? == db.dir.canonicalize()?,
        "数据库目录已改变，请重启应用"
    );
    Ok(file)
}

impl Settings {
    pub fn load(base: &Path) -> Result<Self> {
        let json = match fs::read(base.join("settings.json")) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            other => other?,
        };
        let mut result: Self =
            serde_json::from_slice(&json).context("settings.json 读取失败，请检查设置文件")?;
        result.zoom = result.zoom.clamp(70, 160);
        Ok(result)
    }
    pub fn data_dir(&self, base: &Path) -> Result<PathBuf> {
        if let Some(dir) = &self.database {
            ensure!(
                dir.is_absolute()
                    && dir
                        .join("timeline.db")
                        .metadata()
                        .is_ok_and(|m| m.is_file() && m.len() > 0),
                "找不到已配置的数据库 {}，请恢复磁盘或备份后重试",
                dir.display()
            );
            return Ok(dir.clone());
        }
        Ok(base.into())
    }
    pub fn log_dir(&self, base: &Path) -> PathBuf {
        self.logs.clone().unwrap_or_else(|| base.join("logs"))
    }
    pub fn set_logs(&mut self, dir: &Path) -> Result<()> {
        let dir = local_directory(dir)?;
        crate::diagnostics::append(&dir, "INFO", "log directory selected")
            .context("所选目录无法写入日志")?;
        self.logs = Some(dir);
        Ok(())
    }
    pub fn save(&self, base: &Path) -> Result<()> {
        let mut tmp = NamedTempFile::new_in(base)?;
        serde_json::to_writer_pretty(tmp.as_file_mut(), self)?;
        tmp.as_file().sync_all()?;
        tmp.persist(base.join("settings.json"))
            .context("无法保存设置")?;
        Ok(())
    }
    pub fn migrate(&mut self, base: &Path, db: &mut Db, target: &Path) -> Result<PathBuf> {
        let _guard = exclusive(base, db)?;
        let dir = local_directory(target)?;
        ensure!(
            dir.canonicalize()? != db.dir.canonicalize()?,
            "已在使用这个目录"
        );
        for name in [
            "timeline.db",
            "timeline.db-wal",
            "timeline.db-shm",
            "timeline.db-journal",
        ] {
            ensure!(
                !dir.join(name).try_exists()?,
                "目标目录已有数据库或临时文件，未覆盖任何文件"
            );
        }
        let previous = db.dir.join("timeline.db");
        let dest = dir.join("timeline.db");
        // Also freeze SQLite writers that might not know about our profile lock.
        // Use a different connection so the online backup API can read the WAL.
        let mut owner =
            Connection::open_with_flags(&previous, rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE)?;
        owner.busy_timeout(Duration::from_millis(500))?;
        let reservation = owner
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .context("数据库正在写入，请稍后再试")?;
        let backup = db.backup(false).context("迁移前备份失败")?;
        db.checked_copy(&dest).context("迁移副本写入或校验失败")?;
        let mut next = self.clone();
        next.database = Some(dir.clone());
        let switch = (|| -> Result<Db> {
            let opened = Db::open(&dir)?;
            ensure!(
                opened.snapshot(None)? == db.snapshot(None)?,
                "迁移内容比对失败"
            );
            next.save(base)?;
            Ok(opened)
        })();
        let opened = match switch {
            Ok(d) => d,
            Err(e) => {
                // Only this just-created, never activated copy can be discarded.
                let _ = fs::remove_file(&dest);
                return Err(e.context("未切换数据库，原库仍在使用"));
            }
        };
        *self = next;
        drop(reservation);
        drop(owner);
        *db = opened; // closes the old connection, allowing SQLite to checkpoint and remove WAL
        if ["timeline.db-wal", "timeline.db-shm", "timeline.db-journal"]
            .iter()
            .any(|name| previous.with_file_name(name).exists())
            || fs::remove_file(previous).is_err()
        {
            crate::diagnostics::record("WARN", "migration retained the previous database");
        }
        Ok(backup)
    }
}

pub struct ClearChallenge {
    pub code: String,
    created: Instant,
    version: i64,
    changes: u64,
    dir: PathBuf,
}
impl Db {
    pub(crate) fn checked_copy(&self, dest: &Path) -> Result<()> {
        let tmp = NamedTempFile::new_in(dest.parent().context("无效的备份目录")?)?;
        self.c.backup(rusqlite::MAIN_DB, tmp.path(), None)?;
        {
            let c = Connection::open(tmp.path())?;
            c.pragma_update(None, "journal_mode", "DELETE")?;
            ensure!(
                c.query_row("PRAGMA integrity_check", [], |r| r.get::<_, String>(0))? == "ok",
                "数据库完整性检查未通过"
            );
            ensure!(
                !c.prepare("PRAGMA foreign_key_check")?.exists([])?,
                "数据库关联检查未通过"
            );
        }
        tmp.as_file().sync_all()?;
        tmp.persist_noclobber(dest)
            .context("无法创建副本，目标可能已存在")?;
        Ok(())
    }
    pub fn begin_clear(&self) -> Result<ClearChallenge> {
        let code = self
            .c
            .query_row("SELECT printf('%06d', abs(random() % 1000000))", [], |r| {
                r.get(0)
            })?;
        Ok(ClearChallenge {
            code,
            created: Instant::now(),
            version: self.version()?,
            changes: self.c.total_changes(),
            dir: self.dir.clone(),
        })
    }
    pub fn clear_verified(
        &mut self,
        base: &Path,
        auth: ClearChallenge,
        code: &str,
    ) -> Result<PathBuf> {
        ensure!(
            auth.code == code && auth.created.elapsed() < Duration::from_secs(120),
            "验证码错误或已过期，请重新确认"
        );
        let _guard = exclusive(base, self)?;
        ensure!(
            auth.dir == self.dir
                && auth.version == self.version()?
                && auth.changes == self.c.total_changes(),
            "数据已变化，请重新确认"
        );
        let backup = self.backup(false).context("备份失败，已取消清空")?;
        let tx = self
            .c
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        ensure!(
            auth.version == tx.pragma_query_value(None, "data_version", |r| r.get::<_, i64>(0))?,
            "数据已变化，请重新确认"
        );
        tx.execute_batch("DELETE FROM events; DELETE FROM bindings; DELETE FROM thread_titles; DELETE FROM tasks; DELETE FROM projects;")?;
        tx.commit()?;
        Ok(backup)
    }
}

#[test]
fn expired_challenge_is_rejected() -> Result<()> {
    let sandbox = tempfile::tempdir()?;
    let mut db = Db::open(sandbox.path())?;
    let mut challenge = db.begin_clear()?;
    let code = challenge.code.clone();
    challenge.created -= Duration::from_secs(121);
    assert!(db.clear_verified(sandbox.path(), challenge, &code).is_err());
    Ok(())
}
