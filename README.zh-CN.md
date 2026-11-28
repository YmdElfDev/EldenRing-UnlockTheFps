# UnlockTheFps

[English](README.md) | [简体中文](README.zh-CN.md)

这里是 `UnlockTheFps` 的源码仓库。它是一个 64 位 Rust 原生 MOD，在 ModEngine3 启动的
《艾尔登法环》进程内解除 60 FPS 限制，并提供可配置的软件帧率上限、独占全屏显示模式
选择和仅作用于当前进程的全屏 VSync 控制，不会修改 NVIDIA 或 AMD 驱动配置。

需要安装、配置、故障排查或卸载说明的玩家，请阅读[英文发布包说明](packaging/release/README.md)
或[简体中文发布包说明](packaging/release/README.zh-CN.md)。

[Nexus Mods](https://www.nexusmods.com/eldenring/mods/10437) · [GitHub Releases](https://github.com/YmdElfDev/EldenRing-UnlockTheFps/releases)

玩家包解压后，从 `UnlockTheFps/` 打开 `UnlockTheFps.me3`。根目录的 `README.txt` 是快速说明，配置在 `natives/UnlockTheFps.ini`，完整说明在 `docs/`，许可在 `licenses/`。

使用已有整合配置时，可原位替换旧 DLL，保留两份 INI。改用新目录时，将原有 INI 移到 natives/ 的 DLL 旁，并更新整合配置中原有的 native 路径。

## 兼容性状态

App 1.17.1 和 1.17.2 的两种帧率特征和刷新率特征各有唯一匹配，两段完整回归上下文与 1.17 逐字节一致。维护者在游戏 1.17.2／校准 1.17.3 确认解除帧率限制生效，与 The Convergence 合用时也有效。此次未测量各显示模式的实际刷新率和帧时间。

| 《艾尔登法环》版本 | 可执行文件版本 | 结论 |
| --- | --- | --- |
| App Ver. 1.16.2 / Calibrations Ver. 1.16.1 | 2.6.2.0 | 支持 |
| App Ver. 1.17 / Calibrations Ver. 1.17 | 2.7.0.0 | 同一个 0.4.3 DLL 支持 |

App Ver. 1.17 中两个内存签名仍然各自只有一个匹配位置，相关机器码的语义与 1.16.2
保持一致，只有 RVA 发生移动。MOD 不读取 `regulation.bin` 或其他游戏数据档案，因此
兼容性边界跟随 App 版本，而不是 Calibrations 版本。证据和测试边界见
[兼容性分析](docs/compatibility.zh-CN.md)。

## 仓库目录

```text
.
|-- .github/workflows/       CI 与标签发布自动化
|-- docs/
|   |-- compatibility*.md    逆向兼容性记录
|   `-- release/             玩家文档入口
|-- packaging/
|   |-- release/             打包用快速说明和完整指南
|   `-- manifest.psd1        本地部署与玩家包文件清单
|-- scripts/
|   `-- package.ps1          生成发布包与校验文件的统一入口
|-- src/                     Rust DLL 源码
|-- build.ps1                开发构建及可选的本地部署
|-- RELEASE_NOTES.md         当前 Cargo 包版本的发布说明
|-- UnlockTheFps.ini         运行时默认配置
`-- UnlockTheFps.zh-CN.ini   中文配置示例
```

编译产物在 `target/`，玩家包、源码包和校验文件在 `dist/`。

## 运行时设计

- `src/lib.rs` 负责 DLL 初始化、ModEngine3 初始化函数、读取配置，以及补丁线程与游戏
  启动之间的时序。
- `src/patch.rs` 只扫描 PE 的可执行节，要求上下文签名唯一，然后应用帧时间与全屏刷新率
  补丁。
- `src/dxgi.rs` 捕获 DXGI 工厂和交换链，维护兼容 Overlay 的影子虚表，选择最接近请求值
  的独占全屏显示模式，并控制全屏 `Present` 同步。
- `src/windows.rs` 封装项目所需的最小 Win32 内存、模块、线程和原子指针操作。
- `src/config.rs` 解析 INI，并兼容 0.3.x 的 `disable_fullscreen_vsync` 配置项。

所有内存和虚表修改都只作用于当前进程。`DllMain` 只执行加载器锁下必需的最少工作；
文件读写、签名扫描和 Hook 安装都由初始化工作线程完成。

## 构建与检查

发行工具链为 Rust 1.100.1、MSVC x64 与 Windows SDK。运行 `./scripts/build.ps1` 执行本地完整检查。发布包校验需 Python 3.11+。

需要 64 位 Windows、稳定版 Rust 工具链和 `x86_64-pc-windows-msvc` 目标。

```powershell
rustup target add x86_64-pc-windows-msvc
cargo fmt --all -- --check
cargo clippy --locked --all-targets --target x86_64-pc-windows-msvc -- -D warnings
cargo test --locked --target x86_64-pc-windows-msvc
.\build.ps1
```

`build.ps1` 默认只构建；只有显式提供目标目录时才会部署。要部署到所选 `.me3` 配置旁，
请传入最终的 MOD 目录：

```powershell
.\build.ps1 -DeployDirectory "$env:LOCALAPPDATA\garyttierney\me3\config\profiles\natives\UnlockTheFps"
```

参数指向实际 DLL 目录。已解压新版玩家包时传入其 `natives/` 子目录；旧安装沿用原目录，两份已有 INI 均会保留。单独部署时生成的配置引用同目录的 DLL。

`-ModEngineRoot` 参数仍兼容仓库早期使用的 `mods/eldenring/UnlockTheFps` 布局；新配置应使用
`-DeployDirectory`，因为 ModEngine3 路径相对于所选 `.me3` 配置解析。

## 生成发布包

```powershell
.\scripts\package.ps1
```

脚本会校验 Cargo 版本和 `RELEASE_NOTES.md`，按锁文件构建 Release 目标，把文件暂存到
唯一的 `UnlockTheFps/` 根目录，并在 `dist/` 生成：

```text
UnlockTheFps-v<version>-win64.zip
UnlockTheFps-v<version>-win64.zip.sha256
UnlockTheFps-v<version>-source.zip
UnlockTheFps-v<version>-source.zip.sha256
```

只有在当前 Release DLL 已经构建且确认没有过期时才使用 `-NoBuild`。GitHub 发布工作流
调用同一个脚本，不再维护第二份打包逻辑。

## ModEngine3 集成约定

原生模块必须提前加载并调用导出的初始化函数：

```toml
[[natives]]
enabled = true
load_early = true
initializer = { function = "unlock_the_fps_init" }
path = "natives/UnlockTheFps.dll"
```

DLL 根据自身模块路径查找 `UnlockTheFps.ini` 和 `UnlockTheFps.log`。普通 native 配置可以
加载 DLL，但没有初始化函数时，无法保证游戏继续运行前补丁已经完成。

## 新游戏版本兼容流程

1. 扫描所有 PE 可执行节，并要求每个签名都恰好匹配一次。
2. 比较足够长的上下文指令，确认被修改的操作数仍有相同含义；仅仅匹配到相同字节不能
   作为充分证据。
3. 目标上下文发生变化时，在 `src/patch.rs` 中新增或更新回归测试样本。
4. 运行格式检查、Clippy 和完整的 Windows 目标测试。
5. 在公开声称“完成实测”前，请求离线运行游戏，验证帧节奏、独占全屏、VSync 开关和
   日志输出。

禁止提交游戏可执行文件、反编译工程、提取的专有资源、日志或本地 Nexus 文案草稿。

## 分支演进

当前主线包含独占全屏高刷新率 VSync 和兼容 Overlay 的 DXGI 虚表实现。以下历史分支
保留用于比较：

- `legacy/manual-driver-vsync-off`：最初的内存补丁实现。
- `legacy/process-local-vsync-off`：最早经过验证的进程内全屏 VSync 关闭 Hook。
- `experiment/dxgi-overlay-compat`：进入发布准备阶段前的 Overlay 安全 DXGI Hook 实验。

## 安全与许可证

本 MOD 会修改游戏进程内存。不要配合 Easy Anti-Cheat 或官方匹配使用。签名发生变化、
找不到或不唯一时，程序会拒绝写入。

项目自 0.4.4 起采用 GPL-3.0-only。改编自上游项目的代码署名见 `THIRD_PARTY_NOTICES.md`。
