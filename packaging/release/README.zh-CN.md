# UnlockTheFps 0.4.4

快速安装：完整解压玩家 ZIP，保持 UnlockTheFps.dll 和两个 INI 的相对位置，用 ModEngine3 打开同目录的 UnlockTheFps.me3。已有整合包配置的玩家可合并其中的 native 条目，升级前保留自用 INI。

[English](README.md) | [简体中文](README.zh-CN.md)

解除《艾尔登法环》在独占全屏、无边框和窗口模式下的 60 FPS 限制。可以设置
10–1000 FPS 自定义上限、保留 VSync，并在不修改 NVIDIA 或 AMD 驱动配置的情况下
使用高刷新率显示器。

已配合 The Convergence 和 Seamless Co-op 测试。

## 游戏版本兼容性

App 1.17.1 和 1.17.2 的两种帧率特征和刷新率特征各有唯一匹配，两段完整回归上下文与 1.17 逐字节一致。这两版的实际刷新率和帧时间仍需实机验证。

- 《艾尔登法环》App Ver. 1.16.2 / Calibrations Ver. 1.16.1。
- 《艾尔登法环》App Ver. 1.17 / Calibrations Ver. 1.17。

现有 0.4.3 DLL 已针对 App Ver. 1.17 完成兼容性确认，无需修改二进制或配置。
UnlockTheFps 修改可执行代码，但不读取 regulation 或其他游戏数据文件，因此仅更新
Calibrations 不会直接影响本 MOD。

## 功能

- 可配置 10–1000 FPS 软件帧率上限。
- 在独占全屏、无边框和窗口模式下解除帧率限制。
- 三种显示模式均可继续使用 VSync。
- 独占全屏高刷新显示模式选择。
- 自动选择最接近请求刷新率的支持模式，包括 119.88 Hz、240.016 Hz 等分数模式。
- 可以只在 MOD 进程内关闭独占全屏 VSync。
- 不修改驱动配置、存档或磁盘上的游戏可执行文件。
- 发布包包含英文和简体中文说明。

0.4.3 还包含 DXGI 兼容性修复，覆盖在本 MOD 之前或之后 Hook 的 Overlay、后续接口扩展，
以及 COM 虚表从内存区域边界开始的实现。不要同时运行另一个 FPS 解锁器。

## 运行要求与在线警告

Windows x64 版 DLL 依赖 VCRUNTIME140.dll。系统缺少此文件时，安装 Microsoft Visual C++ v14 x64 可再发行组件。https://learn.microsoft.com/en-us/cpp/windows/latest-supported-vc-redist/

- 64 位 Windows。
- 《艾尔登法环》。
- 支持原生 DLL、`load_early` 和 initializer 的当前版
  [ModEngine3](https://me3.help/en/latest/)。

**本 MOD 会修改游戏进程内存。不要配合 Easy Anti-Cheat 或官方匹配使用。** 请使用
ModEngine3 的受保护环境或其他明确支持的离线方案。Seamless Co-op 不使用《艾尔登法环》
官方匹配，因此可以配合使用。

## 安装前须知：`.me3` 配置和相对路径

当前 ModEngine3 配置文件名类似 `eldenring-default.me3`。它是使用 TOML 语法的纯文本
文件，扩展名为 `.me3`。编辑实际由启动器加载的配置。

配置文件中的路径相对于该 `.me3` 文件解析，不会自动相对于游戏目录或 `me3.exe`。

## 简易安装：ME3 Manager

[ME3 Manager](https://2pz.github.io/me3-manager-help/) 是 ModEngine3 的可选第三方图形界面。

1. 安装 [ModEngine3](https://me3.help/en/latest/)。ME3 Manager 首次启动时也可以引导安装。
2. 打开 ME3 Manager，选择《艾尔登法环》和要使用的配置。
3. 将下载的 UnlockTheFps ZIP 拖入 Manager，并按提示操作。
4. 打开 UnlockTheFps 的高级 native 选项，设置：
   - 提前加载（Load early）：启用
   - 初始化器类型（Initializer type）：function
   - 初始化函数（Initializer function）：`unlock_the_fps_init`
5. 从 ME3 Manager 启动游戏。

不同 Manager 版本的控件文字可能略有不同。生成的 native 条目必须包含：

```toml
load_early = true
initializer = { function = "unlock_the_fps_init" }
```

## 手动安装 ModEngine3

以下说明适用于 Windows 标准安装和官方便携包。

1. 找到你实际启动的 `.me3` 配置。

   Windows 标准安装的默认位置：

   ```text
   %LOCALAPPDATA%\garyttierney\me3\config\profiles\eldenring-default.me3
   ```

   官方便携包的 `eldenring-default.me3` 位于 ModEngine3 解压目录。

2. 在 `.me3` 配置旁创建 `natives` 文件夹（如果尚不存在），把完整的
   `UnlockTheFps` 文件夹解压进去：

   ```text
   <配置文件夹>\
   |-- eldenring-default.me3
   |-- eldenring-mods\
   `-- natives\
       `-- UnlockTheFps\
           |-- UnlockTheFps.dll
           |-- UnlockTheFps.ini
           |-- UnlockTheFps.zh-CN.ini
           |-- README.md
           |-- README.zh-CN.md
           |-- RELEASE_NOTES.md
           |-- LICENSE.md
           `-- THIRD_PARTY_NOTICES.md
   ```

3. 保留配置的原有内容并追加：

   ```toml
   [[natives]]
   enabled = true
   load_early = true
   initializer = { function = "unlock_the_fps_init" }
   path = 'natives/UnlockTheFps/UnlockTheFps.dll'
   ```

4. 保存并启动同一份配置。标准安装可以双击 `.me3` 文件，或运行：

   ```text
   me3 launch -p eldenring-default
   ```

   官方便携包则运行 `launch-eldenring-mods.bat`。

`natives` 只是惯用目录名，并非强制要求。使用其他布局时，把 UnlockTheFps 文件放在一起，
并让 `path` 从所选 `.me3` 文件正确指向 DLL。

## The Convergence 安装

1. 把完整的 `UnlockTheFps` 文件夹解压到 `ConvergenceER` 主目录：

   ```text
   ConvergenceER/
   |-- me3/
   |-- mod/
   |-- UnlockTheFps/
   `-- Start_Convergence.bat
   ```

2. 打开与当前方案对应的配置：
   - 不使用 Seamless Co-op：`ConvergenceER\me3\convergence.me3`
   - 使用 Seamless Co-op：`ConvergenceER\me3\convergence - seamless.me3`
3. 追加：

   ```toml
   [[natives]]
   enabled = true
   load_early = true
   initializer = { function = "unlock_the_fps_init" }
   path = './../UnlockTheFps/UnlockTheFps.dll'
   ```

4. 保存配置，通过 The Convergence 自带启动器正常启动。

## 配置

编辑 `UnlockTheFps.dll` 同级目录下的 `UnlockTheFps.ini`，然后重启游戏。配置不会热加载。

`UnlockTheFps.zh-CN.ini` 只是中文示例，DLL 只读取 `UnlockTheFps.ini`。

```ini
[FRAMERATE]

target_framerate = 120
unlock_refresh_rate = 1
fullscreen_vsync = 1
fullscreen_refresh_rate = 0
```

### `target_framerate`

设置所有显示模式下的软件帧率上限，接受 10 到 1000 之间的整数。

### `unlock_refresh_rate`

移除游戏在独占全屏路径中强制使用的 60 Hz 值，推荐设为 `1`。

### `fullscreen_vsync`

- `1`：独占全屏时保留 VSync。
- `0`：只在 MOD 进程内关闭 VSync，可能造成画面撕裂，但不会修改驱动配置。

无边框和窗口模式仍使用《艾尔登法环》与 Windows 选择的正常呈现行为。

### `fullscreen_refresh_rate`

设为 `0` 时，`target_framerate` 同时作为独占全屏请求刷新率。也可以单独指定，例如：

```ini
target_framerate = 120
fullscreen_refresh_rate = 240
```

这会把软件帧率限制为 120 FPS，同时请求 240 Hz 独占全屏显示模式。

## 请求刷新率与实际刷新率

配置值只是请求，不保证存在完全相同的模式。可用模式取决于显示器 EDID、分辨率、线缆
带宽、显卡、驱动、HDR、色深和 Display Stream Compression。

UnlockTheFps 会选择与请求值差距最小的 DXGI 支持模式；距离相同时优先较高的一档。
例如 3840x2160 只提供 120.000 和 240.016 Hz 时：

- 请求 120 Hz 会选择 120.000 Hz；
- 请求 165 Hz 会选择更接近的 120.000 Hz；
- 请求 240 Hz 会选择 240.016 Hz。

所选模式会写入 `UnlockTheFps.log`：

```text
selected 3840x2160 exclusive-fullscreen mode at 120.000 Hz via ResizeTarget (requested 165 Hz)
```

软件帧率限制与同步刷新率上限相互独立。如果 `target_framerate` 为 165，而独占全屏
VSync 同步到 120 Hz，最终呈现速度最多为 120 FPS。CPU、GPU 或游戏负载也可能进一步
降低帧率。

## 故障排查

### 没有生成 `UnlockTheFps.log`

确认：

- 启动的是刚才编辑的同一份 `.me3` 配置；
- DLL 确实位于配置的相对路径；
- `load_early` 为 `true`；
- 初始化函数严格写成 `unlock_the_fps_init`。

### 修改设置后没有变化

请编辑 `UnlockTheFps.ini`，不要编辑 `UnlockTheFps.zh-CN.ini`，然后重启游戏。

### 独占全屏仍然是 60 Hz

设置 `unlock_refresh_rate = 1`，检查 `UnlockTheFps.log` 中 DXGI 公布并选择的模式，同时
确认没有加载其他 FPS 解锁器。

### 找不到 `.toml` 文件或 `mods/eldenring`

请编辑实际启动的 `.me3` 配置。旧 `.toml` 文件名和 `mods/eldenring` 目录都不是必要条件；
路径相对于 `.me3` 文件解析。

## 卸载

使用 ME3 Manager 时，从所选配置中禁用或移除 UnlockTheFps。手动安装时，删除配置中的
UnlockTheFps `[[natives]]` 块，然后删除安装的 `UnlockTheFps` 文件夹。

本 MOD 不会对《艾尔登法环》造成永久修改。

## 源码、问题反馈与许可证

源码与问题跟踪：
[github.com/YmdElfDev/EldenRing-UnlockTheFps](https://github.com/YmdElfDev/EldenRing-UnlockTheFps)

报告问题时请附上游戏版本、ModEngine3 版本、显示模式、`UnlockTheFps.ini`、
`UnlockTheFps.log` 和相关 `.me3` native 配置块。

项目自 0.4.4 起采用 GPL-3.0-only，详见 `LICENSE.md` 与 `THIRD_PARTY_NOTICES.md`。
