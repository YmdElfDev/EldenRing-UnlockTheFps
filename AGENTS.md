# AGENTS.md

本文件给在本仓库中工作的 AI Agent 提供长期维护上下文。它是普通 Markdown 文档，作用域
覆盖整个仓库；如果以后某个子目录出现更具体的 `AGENTS.md`，则以距离目标文件最近的一份
为准。用户当前指令始终高于本文件。

## 项目目标

UnlockTheFps 是《艾尔登法环》的 64 位 Rust 原生 MOD，通过 ModEngine3 提前加载到游戏
进程。它解除 60 FPS 限制，提供 10–1000 FPS 软件上限，并在独占全屏下选择高刷新显示
模式和控制 VSync。所有修改只作用于当前进程，不改显卡驱动配置、存档或磁盘上的游戏
可执行文件。

这是内存补丁项目。不要建议配合 Easy Anti-Cheat 或官方匹配使用，也不要把任何游戏
二进制、提取资源、反编译数据库或运行日志提交到 Git。

## 开始工作前

1. 先运行 `git status --short`，保留用户已有修改和未跟踪文件。
2. 阅读根目录 `README.zh-CN.md`，玩家行为则阅读 `docs/release/README.zh-CN.md`。
3. 涉及游戏更新、签名或 Hook 时，继续阅读 `docs/compatibility.zh-CN.md`。
4. 涉及发布内容时，同时检查 `Cargo.toml`、`Cargo.lock`、`RELEASE_NOTES.md`、
   `packaging/manifest.psd1` 和 `.github/workflows/`。
5. 优先使用 `rg` / `rg --files` 搜索，不要把 `target/`、`.idea/` 或本机逆向产物当成源码。

## 目录职责

- `src/`：DLL 运行时代码与单元测试。
- `docs/release/`：玩家版 README 的唯一源码；打包后映射成 ZIP 根目录里的
  `README.md` 和 `README.zh-CN.md`。不得写入构建教程。
- `docs/compatibility*.md`：游戏版本兼容性、逆向证据与测试边界。
- `packaging/manifest.psd1`：本地部署和发布包共享的内容清单。新增发布文件时只在这里
  定义一次，再验证两条路径。
- `scripts/package.ps1`：唯一正式打包入口；生成单一 `UnlockTheFps/` 根目录的 ZIP 和
  `.sha256`。
- 根目录 `README*.md`：源码架构、构建、测试和维护说明，不承担完整玩家安装教程。
- `RELEASE_NOTES.md`：只描述当前 `Cargo.toml` 版本，首行必须为
  `# UnlockTheFps <version>`。
- `docs/nexusmods-full-description.bbcode`：维护者本地 Nexus 草稿，已被 `.gitignore`
  精确排除，禁止加入 Git。

## 运行时架构与不变量

- `src/lib.rs`：`DllMain` 只保存模块句柄、关闭线程通知并启动工作线程；禁止在加载器锁内
  增加文件 I/O、复杂扫描或等待。导出函数名必须保持 `unlock_the_fps_init`。
- `src/patch.rs`：只扫描 PE 可执行节；签名找不到或匹配多次时必须安全失败。写补丁前后
  保留目标值校验。更改签名时同时加入真实上下文回归样本。
- `src/dxgi.rs`：DXGI COM ABI、虚表索引和接口长度必须逐项核对。影子虚表需要兼容在本
  MOD 前后安装 Hook 的 Overlay、接口扩展、外部影子表和内存区域边界。不要为了简化而
  移除链式调用或原子发布逻辑。
- `src/windows.rs`：所有裸指针、内存保护和原子指针操作都属于高风险边界。保持范围检查、
  溢出检查、页保护恢复和指令缓存刷新。
- `src/config.rs`：未知键保持可忽略，数值范围为 10–1000；兼容旧键
  `disable_fullscreen_vsync`，新键 `fullscreen_vsync` 优先。

项目使用 Rust 2024 edition，并设置 `#![deny(unsafe_op_in_unsafe_fn)]`。新增 `unsafe`
操作必须使用明确的 `unsafe {}`，同时让附近的检查或注释说明其前置条件。

## 必须执行的检查

普通代码或构建改动至少运行：

```powershell
cargo fmt --all -- --check
cargo clippy --locked --all-targets --target x86_64-pc-windows-msvc -- -D warnings
cargo test --locked --target x86_64-pc-windows-msvc
.\build.ps1
```

打包、文档清单或工作流改动还要运行：

```powershell
.\scripts\package.ps1 -NoBuild
```

然后检查 ZIP 只有一个 `UnlockTheFps/` 根目录，包含 DLL、两个 INI、两份玩家 README、
许可证、第三方声明和发布说明；同时验证 `.sha256`。不要用手工复制的目录冒充脚本产物。

## 新游戏版本兼容性流程

1. 记录游戏 UI 中的 App/Calibrations 版本和 `eldenring.exe` 文件版本、大小、SHA-256。
2. 对所有可执行 PE 节扫描 `src/patch.rs` 的签名，要求每个目标唯一。
3. 比较命中点周围的完整基本块，并用 Ghidra 确认控制流、对象字段、浮点帧时间和 DXGI
   刷新率分数语义。不要只因签名字节仍能匹配就下结论。
4. 把可公开且不含专有二进制的证据写入 `docs/compatibility*.md`，把精简的真实字节上下文
   加入测试。
5. 静态分析通过后仍需离线运行测试。若当前环境不能直接启动 Steam 游戏，应向维护者
   提供短小、可复现的测试矩阵或日志采集脚本，不要声称已经完成运行时验证。

截至 0.4.3，App Ver. 1.16.2（exe 2.6.2.0）与 App Ver. 1.17（exe 2.7.0.0）的两处
目标基本块相同，1.17 只将两个 RVA 后移 `0x1E00`。MOD 不读取 `regulation.bin` 或游戏
数据档案，因此 Calibrations 版本不是直接兼容性边界。

维护者当前可能提供以下仓库外资源；使用前先确认路径存在，并只读处理游戏备份：

- ModEngine3 源码：`D:\Projects\RustroverProjects\me3`
- 两个游戏版本备份：`I:\backup\艾尔登法环`
- Ghidra：`D:\DevTools\Ghidra`

游戏必须通过 Steam 切换库并离线启动，自动化 Agent 不应擅自改 Steam 库或启动在线
游戏。

## 构建、部署与发布

- 开发构建使用 `.\build.ps1`，默认不会部署。需要部署时优先显式传入最终目录
  `-DeployDirectory`；兼容旧布局时才使用 `-ModEngineRoot`。脚本覆盖 DLL 和文档，但保留
  已有 INI。
- 正式产物使用 `.\scripts\package.ps1`。版本来自 Cargo 元数据，不要在脚本或工作流中
  再维护另一份版本号。
- 更新版本时同步修改 `Cargo.toml`、`Cargo.lock`、两份玩家 README 的标题和
  `RELEASE_NOTES.md` 首行；运行完整检查与打包验证后再创建 `v<version>` 标签。
- `.github/workflows/ci.yml` 对源码执行格式、Clippy、测试和打包冒烟检查。
- `.github/workflows/release.yml` 校验标签与 Cargo 版本一致，运行同等检查，调用同一个
  打包脚本，再发布 ZIP 和 SHA-256。不要把文件清单重新内联到 YAML。
- GitHub Release 和 Nexus 的用户可见说明必须与 `docs/release/`、兼容性记录和实际验证
  状态一致。没有重新构建的兼容性确认应明确写成“同一个 DLL 已验证兼容”，不要虚构
  二进制变化。

## 历史摘要

更早的对话已经丢失，以下只记录可由 Git 提交和现有代码确认的演进：

- `92e9340`：建立 ModEngine3 进程内帧率/刷新率内存补丁和基本配置。
- `f134dbd`：尝试在游戏主逻辑前同步完成补丁。
- `c0f09de`：加入独占全屏 `Present` Hook，实现进程内 VSync 关闭。
- `72b2865`、`913f336`：加入高刷新独占全屏 VSync、最接近模式选择及请求值/实际值说明。
- `9a08507`、`5ee5b9b`：整理主线、中文文档和玩家版 README；玩家版 README 后来在
  `a67b1a4` 的 0.4.1 发布准备中删除，本次目录重构恢复为 `docs/release/`。
- `bb04864`、`809ebee`：实现 Overlay 安全的 DXGI Hook，并修复被截短的影子虚表。
- `9c128e5`：建立自动 GitHub Release 工作流。
- `44fe6d5`、`d50eb43`：兼容位于内存区域边界的 DXGI 虚表，并准备 0.4.3。

历史分支 `legacy/manual-driver-vsync-off`、`legacy/process-local-vsync-off` 和
`experiment/dxgi-overlay-compat` 用于保留关键阶段，不要在没有明确理由时删除或重写。

## 文档与提交要求

- 简体中文使用全角中文标点，代码、路径、键名和 API 保持原文。
- 改变用户行为时同步更新英文/中文玩家 README、根目录源码 README、INI 注释和发布说明
  中受影响的部分。
- 提交应聚焦，禁止顺带格式化或覆盖用户的无关修改；禁止使用破坏性 Git 命令恢复工作树。
- 最终交付需说明执行过哪些检查、哪些验证仍需要真实游戏，以及生成物的准确路径。
