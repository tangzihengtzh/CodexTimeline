# Codex Timeline 操作约定

本文件随发布包分发并内置于 progress.exe。可用 `progress agents` 查看。默认库为 `%USERPROFILE%\.codex-timeline\timeline.db`。用户可从设置迁移数据库。工作台、CLI 和 Hook 在相同用户配置目录读取 settings.json，必须使用同版本 progress.exe 访问当前库。不要将本地数据库、真实对话 ID、署名索引、对话全文或包含它们的测试数据提交到任何项目。

## 登记由用户决定

1. 先按全局规则使用 git-changelog-signature 核对项目、变更记录和工作区。查询或单次问答不要求登记。不要自动遍历其他项目和历史会话。
2. 持续性任务先运行 `progress mine`，只查当前对话。已有同一目标的有效授权时，不重复征询关联。已停用的不主动重开。新对话、新项目、新目标均需先简短征询，要说明项目和任务、仅限当前对话、可撤销。不答、含糊、拒绝都不登记，继续原工作。不要为拒绝写入记录，本对话不反复询问。
3. 仅在明确同意后，可用 `progress list --root <项目根目录>` 查重。已有任务用 `progress link <编号> --consent`，新项目用 `progress register --root <目录> --project <项目名> --color '0x5276D4' --task <任务> --category <方向> --consent`，示例色替换为实际六位 RGB 字符串。已有项目新增任务时省略 `--color` 继承原色。登记使用真实工作目录，不以工作区的上层目录代替项目。登记另一任务需单独同意。工具自动读取当前对话标识。
4. 用 `progress show <编号>` 读取现场和 rev。结合实际工作区核验。授权关联与打进度节点分开。只在用户明确指定或同意某个具体节点后记录一次。默认不写，不逐轮询问，不因调试、测试、等待、恢复、完结或提交自动写入。细节由各项目的 Git 和 CHANGELOG.md 管理。约定的节点达成后用 `progress log <编号> --confirmed --summary <成果> --next <下一步> --rev <版本号>`。也可传 `--json <UTF-8文件或->`，从标准输入发送 JSON 时保证 UTF-8。不要保存敏感信息。冲突时重新读现场，核对后再写。
5. kind 为 progress、decision、status 或 note。status 为 active、waiting、blocked、paused、ready 或 done。waiting 必填 reason 和 resume，可填 follow_up（YYYY-MM-DD）。next、unresolved、decision 和相对路径 files 分别记录下一步、遗留问题、决策与已修改文件。留空字符串可清除现场字段。可选 Hook 仅记录已授权对话的活动，不代表进度。
6. 每次获准提交仍按 git-changelog-signature 预留、写日志、同次提交、record、check、回执。仅当本任务已登记、用户明确同意将本次提交作为节点，且核验为本对话提交时，执行 `progress attach <编号> <提交哈希> --confirmed`。同一成果不再用 log 重复记录。失败单独说明，不要重提或补造署名。回复中保留完整署名，供搜索聊天。无提交不占号。本软件不授权 Git 操作。
7. 用户要求停止时立即 `progress stop <编号>`，保留既有历史。未经同意不能用手动入口绕开授权。启动新对话不继承旧对话的登记权限。

## 时间线导图的主动登记

- 询问是否登记时，一并提出简明的项目名、任务和对话简称。以用户指定内容为准，已明确同意时不重复询问。项目名按实际项目沿用，简称概括本次对话处理的主题，不复制用户原话或敏感内容。
- 新项目登记时一并建议具体的 RGB 色值，沿用用户指定的颜色。可与其他项目同色，按项目编号区分。项目库里可修改项目颜色。
- 同意后在 register 或 link 中加 `--thread-title <简称>`。第一次登记形成项目标题卡片和对话时间线，登记和停用只改变关联状态。双方约定的节点按本对话标识归入。无需单独维护导图。旧记录缺少标题时显示任务名。用户提出更名时运行 `progress name <编号> <简称>`，只影响本项目里当前已授权对话的显示名。
- 同一项目同一对话即使涉及多个任务也共用一条时间线，仍须按任务逐一授权。不得用新增任务模拟额外对话，不得推测其他对话的身份、标题或历史。手动笔记不归入任何对话。

若用户主动要求补录本对话的旧进展，先明确登记对应任务，再将有时间证据的成果摘要交用户核对。确认后使用 `progress backfill <编号> --json - --confirmed`，输入含 at（带时区 RFC3339）、summary 和可选 decision 的 JSON 数组。补录不推断现状，不恢复其他对话的授权，不导入对话全文。已有署名提交应使用 attach 核验。

## 开发本软件

- Rust + SQLite + WebView2。界面资源随编译嵌入，不依赖外部服务器。修改后运行 cargo fmt、cargo test --release、cargo clippy --release --all-targets -- -D warnings 以及相关界面验证。
- 测试必须使用隔离的 TIMELINE_HOME。发布脚本只更新本项目 dist，不能覆盖用户数据或擅自启用 Hook。
- 维护根目录 CHANGELOG.md。未发布阶段只写未发布变更，不分配提交署名。
