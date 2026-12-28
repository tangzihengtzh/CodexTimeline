use super::*;
use std::process::Command;
use url::Url;

pub fn thread_uri(thread: &str) -> Result<String> {
    validate_thread(thread)?;
    Ok(format!("codex://threads/{thread}"))
}

pub fn handoff(root: &str, id: i64) -> String {
    format!(
        "请接手 Codex Timeline 任务 #{id}，项目目录为「{root}」。先按 progress-tracker 技能询问是否关联本对话，未经同意不登记。获准后读取任务现场，核对项目规则、变更记录和工作区再继续。仅在双方明确约定后记录进度节点。"
    )
}
pub fn new_uri(root: &str, id: i64, workspace: Option<&str>) -> String {
    let mut url = Url::parse("codex://threads/new").unwrap();
    if let Some(path) = workspace {
        url.query_pairs_mut().append_pair("path", path);
    }
    url.query_pairs_mut()
        .append_pair("prompt", &handoff(root, id));
    url.to_string().replace('+', "%20")
}

#[cfg(windows)]
fn launch(target: &str) -> Result<()> {
    use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};
    let wide: Vec<u16> = target.encode_utf16().chain([0]).collect();
    // Only validated local paths and fixed-scheme URLs reach the shell. No command interpreter.
    let code = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            windows_sys::w!("open"),
            wide.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    } as isize;
    ensure!(
        code > 32,
        "Windows 未能打开目标（{code}）。可复制署名搜索聊天。"
    );
    Ok(())
}
#[cfg(not(windows))]
fn launch(_target: &str) -> Result<()> {
    anyhow::bail!("请在 Windows 上使用跳转")
}

pub fn open_dir(path: &Path) -> Result<()> {
    launch(&folder(path)?)
}
pub fn open_chat(thread: &str) -> Result<()> {
    launch(&thread_uri(thread)?)
}
pub fn start_chat(root: &str, id: i64, workspace: Option<&Path>) -> Result<()> {
    let root = folder(Path::new(root))?;
    let workspace = workspace.map(folder).transpose()?;
    if let Some(dir) = &workspace {
        ensure!(
            Path::new(&root).starts_with(dir),
            "指定的 Codex 工作区必须包含项目目录"
        );
    }
    launch(&new_uri(&root, id, workspace.as_deref()))
}
pub fn open_changelog(root: &str) -> Result<()> {
    let base = Path::new(root).canonicalize()?;
    let file = base.join("CHANGELOG.md");
    ensure!(
        file.is_file() && file.canonicalize()?.starts_with(&base),
        "项目根目录未找到 CHANGELOG.md"
    );
    Command::new("notepad.exe").arg(file).spawn()?;
    Ok(())
}

pub(crate) struct Commit {
    pub at: String,
    pub oid: String,
    pub signature: String,
    pub subject: String,
}
fn invoke(root: &str, bin: &str, args: &[&str]) -> Result<String> {
    let mut cmd = Command::new(bin);
    cmd.current_dir(root).args(args);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let output = cmd.output().with_context(|| format!("不能运行 {bin}"))?;
    ensure!(
        output.status.success(),
        "{} 调用失败，请检查工具、仓库和提交号",
        bin
    );
    Ok(String::from_utf8(output.stdout)?)
}

fn signature_is_valid(s: &str) -> bool {
    s.len() == 20
        && s.starts_with("Submit_")
        && s.as_bytes()[15] == b'_'
        && chrono::NaiveDateTime::parse_from_str(s, "Submit_%Y%m%d_%H%M").is_ok()
}

fn proof_line(output: &str) -> Result<(String, String)> {
    let lines: Vec<_> = output.lines().filter(|l| !l.trim().is_empty()).collect();
    ensure!(lines.len() == 1, "署名缺失或不唯一，请先核对提交");
    let parts: Vec<_> = lines[0].split_whitespace().collect();
    ensure!(
        parts.len() == 3
            && parts[2] == "current-thread"
            && signature_is_valid(parts[1])
            && matches!(parts[0].len(), 40 | 64)
            && parts[0].bytes().all(|b| b.is_ascii_hexdigit()),
        "署名未核验为当前对话，未关联。请先按 git-changelog-signature 执行 record 和 check"
    );
    Ok((parts[0].to_owned(), parts[1].to_owned()))
}
pub(crate) fn verified_commit(root: &str, thread: &str, reference: &str) -> Result<Commit> {
    ensure!(thread == current_thread()?, "只能核验当前对话提交");
    ensure!(
        reference == "HEAD"
            || signature_is_valid(reference)
            || ((7..=64).contains(&reference.len())
                && reference.bytes().all(|b| b.is_ascii_hexdigit())),
        "仅支持 HEAD、Git 哈希或完整署名"
    );
    let codex = env::var_os("CODEX_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env::var_os("USERPROFILE").unwrap_or_default()).join(".codex")
        });
    let script = codex.join("skills/git-changelog-signature/scripts/signature.py");
    ensure!(
        script.is_absolute() && script.is_file(),
        "未找到本机 git-changelog-signature 技能"
    );
    let reply = invoke(
        root,
        "python",
        &[
            "-X",
            "utf8",
            script.to_str().context("技能目录编码错误")?,
            "check",
            reference,
        ],
    )?;
    let (oid, signature) = proof_line(&reply)?;
    let info = invoke(root, "git", &["show", "-s", "--format=%ct%n%s", &oid])?;
    let mut lines = info.lines();
    let epoch = lines.next().context("未找到提交日期")?.trim().parse()?;
    let at = chrono::DateTime::from_timestamp(epoch, 0)
        .context("提交日期不合法")?
        .with_timezone(&Local)
        .to_rfc3339_opts(chrono::SecondsFormat::Millis, false);
    let subject = lines.next().unwrap_or("Git 提交").to_string();
    let diff = invoke(
        root,
        "git",
        &[
            "show",
            "--format=",
            "--first-parent",
            "--no-ext-diff",
            "--no-textconv",
            "--no-color",
            "-U0",
            &oid,
            "--",
            ":(top,icase,glob)**/changelog.md",
        ],
    )?;
    ensure!(
        diff.lines().any(|line| line.starts_with('+')
            && !line.starts_with("+++")
            && line.contains(&signature)),
        "该提交没有新增对应的变更记录署名"
    );
    Ok(Commit {
        at,
        oid,
        signature,
        subject,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn verify_origin() {
        let sample = format!("{} Submit_20250102_1122 ", "a".repeat(40));
        assert!(proof_line(&(sample.clone() + "current-thread\n")).is_ok());
        for suffix in ["unknown", "other-thread", "current-thread\nsecond"] {
            assert!(proof_line(&(sample.clone() + suffix)).is_err());
        }
        assert!(!signature_is_valid("Submit_20250230_1700"));
    }
    #[test]
    fn paths() {
        assert!(thread_uri("abc?prompt=x").is_err());
        let link = new_uri("E:\\研发 & C++", 42, Some("E:\\研发 & C++"));
        let url = Url::parse(&link).unwrap();
        assert_eq!(url.query_pairs().next().unwrap().1, "E:\\研发 & C++");
        let fallback = Url::parse(&new_uri("E:\\研发 & C++", 42, None)).unwrap();
        assert_eq!(fallback.query_pairs().count(), 1);
        assert_eq!(
            fallback.query_pairs().next().unwrap().1,
            handoff("E:\\研发 & C++", 42)
        );
    }
}
