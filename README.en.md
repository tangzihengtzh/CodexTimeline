# Codex Timeline

[简体中文](README.md) · **English** · [Changelog (Chinese)](CHANGELOG.md) · [MIT license](LICENSE)

Codex Timeline is a Windows desktop app for picking up work across Codex conversations. Open a project to see what changed, which decisions were made, and what needs attention next. Open an event and follow its link to return to the original conversation.

![Project focus on the main timeline, with blue gradient shadows under the selected cards](docs/images/timeline.png)

*The interface is in Simplified Chinese. The screenshot uses synthetic projects and conversations from the UI tests.*

## Quick start

### From a Windows x64 package

Extract the package to a permanent folder and run `CodexTimeline.exe`. Keep the desktop app and `progress.exe` on the same version.

### From source

Install the Rust MSVC toolchain for Windows x64, Visual Studio C++ Build Tools, the Windows SDK, and the WebView2 Runtime. The first build needs a populated Cargo cache or internet access. Run these commands in PowerShell from the repository root.

```powershell
.\package.ps1
.\dist\CodexTimeline.exe
```

The script builds both executables and copies the documentation and integration files into `dist`. SQLite is bundled. The app displays embedded assets in WebView2 and runs without a separate web server.

### Optional Codex integration

You can use the desktop app on its own. To let Codex offer to track ongoing work, run the command below from the repository root after choosing a permanent location for the build.

```powershell
.\dist\connect.ps1 -Connect
```

For an extracted package, run `.\connect.ps1 -Connect` inside the package folder. This installs the user-level `progress-tracker` skill and adds or updates a managed block to your Codex `AGENTS.md`. Open a new Codex conversation to load the rules. Run the command again if you move the folder or upgrade to v0.6.0 to refresh both the rules and the skill. Running the script without `-Connect` only generates a sample hook configuration. Hooks stay off by default.

## Track your first task

1. Choose **登记任务** (Register task). Select the project directory, choose an RGB color for a new project, enter the task name, paste a local Codex conversation link, and confirm consent. For an existing task, use **关联对话** (Link conversation). Each task and conversation pair requires separate consent.
2. Open the task and select **记录进度** (Record progress). Write a short result and the next step. For a waiting task, add the reason, what would let work resume, and an optional follow-up date. Reminders appear in the app.
3. Open **时间线** (Timeline) to review related work. Double-click an event in the map to view its task history. Use **原对话** (Original conversation) to reopen the chat in Codex, or **新对话接手** (Hand off to a new conversation) to review a prefilled prompt before sending it.
4. Choose **停止监测** (Stop tracking) to revoke one link. Existing records remain available. A new conversation in the same directory needs its own approval.

**Agree on milestones with Codex.** Linking a conversation grants access to the task. Tell Codex which result to record, or agree on a milestone in advance. Routine debugging, tests, status changes and Git commits do not automatically add cards. Keep implementation details in Git and `CHANGELOG.md`.

If a chat link no longer opens, copy the recorded `Submit_YYYYMMDD_HHMM` identifier into Codex chat search. Results depend on the client's index. Verified commit links require the separate `git-changelog-signature` skill, Git, and Python.

## Explore the timeline

- **导图 (Map)** shows events in chronological order across projects. Click a project or event card to highlight every card with that project ID using a gradient shadow in the project color. Other projects fade, even if they use the same color. Click blank space or press Esc to clear focus. Double-click a project for separate conversation lanes or an event to see its details. Keyboard users can press Space to highlight and Enter to open. Drag to pan, adjust card spacing, and press Esc to return. Labels show gaps in days even when the spacing is compact.
- **Milestones** exclude consent changes. A kickoff can share the project title card. Project history appears separately from conversations when there is no chat attribution. A project or conversation appears when its registration date or any of its records falls in the selected range. Registration alone does not add a milestone.
- **Project colors** apply to both existing and future map cards. Choose a swatch, use the color picker, or type a value such as `0x123456` or `RGB(0x123456)`. Existing projects receive an initial color on upgrade. Change it by clicking the swatch next to the name in **项目库** (Project library).
- **Date ranges** include all time, the last 7, 30, or 90 days, a calendar year, and inclusive custom dates. Rolling ranges include today in local time. Confirmed historical entries appear on the dates they occurred.
- **表格 (Table)** includes manual notes and offers separate status filters. Scroll to change the time scale, drag to pan, and click a date or event for details. The overview heatmap opens this view for the selected day.
- **Window layout** adapts to the available space when you resize the window or switch displays. Wider windows show more records. Tall views let summaries use more lines and stagger dense cards across two rows on each side of the axis. Your chosen zoom, date range, project focus, and viewing position are preserved.
- **Search and display** use Ctrl+K for global search and Ctrl+wheel or Ctrl+plus/minus for zoom. Ctrl+0 resets zoom. Settings include themes, tray mode, and startup at sign-in. Tray mode and startup are off by default.

## Command line

Include `--color '0x123456'` with `register` when creating a project. Choose your own six hexadecimal digits. Additional tasks in the same project inherit its color.

Run these examples from the package folder. Replace `1` with an existing task ID. Conversation-specific commands use the `CODEX_THREAD_ID` supplied by Codex.

```powershell
.\progress.exe --help
.\progress.exe mine
.\progress.exe list --status waiting
.\progress.exe show 1
```

As of v0.6.0, `log` and `attach` require `--confirmed`. Use it only for a milestone the user has explicitly approved. Read the current revision with `show` before writing. Replace `0` below with that revision. If another writer has updated the task, review the new state before retrying.

```powershell
.\progress.exe log 1 --confirmed --rev 0 --summary "Verified the data import" --next "Check duplicate rows"
```

## Local data and privacy

The repository includes the schema. The app creates its own database locally. It does not scan past conversations, store full chat transcripts, or sync records to the cloud. Optional activity hooks only update activity for eligible linked conversations.

| Item | Default location |
| --- | --- |
| User profile | `%USERPROFILE%\.codex-timeline` |
| Database | `timeline.db` in the profile |
| Preferences and diagnostics | `settings.json` and `logs\` in the profile |
| Database backups and JSON exports | `backups\` and `exports\` beside the database |

Keep the database, backups, and exports private. They contain plaintext project paths, task summaries, conversation identifiers, and commit metadata. Use **设置 → 数据管理** (Settings → Data management) for backups and exports. Restore from a database backup. JSON exports are for review. **设置 → 存储** (Settings → Storage) lets you move the database. Use the same `TIMELINE_HOME` for the app, CLI, and hooks when working with a separate profile.

The [data and integration guide (Chinese)](数据与接入.md) covers recovery, migration, diagnostics, optional hooks, and CLI commands.

## Development checks

Run from the repository root. The UI tests use Python, Playwright, and Chromium. The signature test also requires a local installation of the `git-changelog-signature` skill. Tests use fixtures and temporary data.

```powershell
cargo fmt --check
cargo build --release --locked
cargo test --release --locked
cargo clippy --release --locked --all-targets -- -D warnings
python -X utf8 tests/ui_smoke.py
python -X utf8 tests/map_smoke.py
python -X utf8 tests/color_smoke.py
python -X utf8 tests/range_smoke.py
python -X utf8 tests/dense_smoke.py
python -X utf8 tests/resize_smoke.py
python -X utf8 tests/settings_smoke.py
python -X utf8 tests/signature_smoke.py
```
