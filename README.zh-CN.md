# UnlockTheFps

[English](README.md) | [简体中文](README.zh-CN.md)

`UnlockTheFps.dll` 是一个面向《艾尔登法环》和 ModEngine3 的 64 位 Rust 原生 MOD。它将
[`luca2040/EldenRingAutoFPSUnlocker`](https://github.com/luca2040/EldenRingAutoFPSUnlocker)
中的帧时间与全屏刷新率内存补丁移植到了游戏进程内部。

主线版本支持独占全屏下的高刷新率垂直同步。除了在 ModEngine3 的 `before_game_main`
阶段同步应用内存补丁以外，它还会捕获游戏的 DXGI 交换链，从显示器支持的全屏模式中
选择最接近配置值的刷新率，并控制全屏 `Present` 的同步间隔。窗口和无边框模式仍使用
游戏自己选择的同步间隔。

仓库保留三个面向使用者的版本：

- `main`：经过实测的独占全屏高刷新率 VSync 主线版本。
- `legacy/manual-driver-vsync-off`：最初的内存补丁版本，需要在显卡驱动中覆盖游戏的
  VSync 设置。
- `legacy/process-local-vsync-off`：经过实测的进程内独占全屏 VSync 关闭版本。

## 构建与部署

在 PowerShell 中运行：

```powershell
.\build.ps1
```

脚本使用 `x86_64-pc-windows-msvc` 目标构建，并部署以下文件；现有 INI 不会被覆盖：

```text
mods/eldenring/UnlockTheFps/UnlockTheFps.dll
mods/eldenring/UnlockTheFps/UnlockTheFps.ini
mods/eldenring/UnlockTheFps/UnlockTheFps.zh-CN.ini
```

使用 `./build.ps1 -NoDeploy` 可以只构建而不部署。

将源码项目移到其他位置后，可以显式指定 ModEngine3 目录：

```powershell
.\build.ps1 -ModEngineRoot "D:\Apps\ModEngine"
```

## ModEngine3 配置

独占全屏功能要求早期加载并指定初始化函数：

```toml
[[natives]]
enabled = true
load_early = true
initializer = { function = "unlock_the_fps_init" }
path = "mods/eldenring/UnlockTheFps/UnlockTheFps.dll"
```

DLL 根据自身所在位置查找 INI 和日志，不依赖 ModEngine3 的工作目录。每次启动都会在
DLL 同级目录重新创建 `UnlockTheFps.log`。

`load_early` 会把 DLL 从 `after_game_main` 移到 `before_game_main` 阶段。初始化函数会等待
后台补丁线程完成，然后 ModEngine3 才允许游戏继续运行。普通 native 配置仍然兼容，
但无法保证这个执行顺序。

## INI 配置

DLL 只读取名为 `UnlockTheFps.ini` 的文件。`UnlockTheFps.zh-CN.ini` 是键名完全相同的
中文参考版本；需要时可以把其中的注释和值复制到 `UnlockTheFps.ini`。

```ini
[FRAMERATE]
target_framerate = 120
unlock_refresh_rate = 1
fullscreen_vsync = 1
fullscreen_refresh_rate = 0
```

`target_framerate` 接受 10 到 1000 之间的整数。`unlock_refresh_rate` 控制游戏的全屏
60 Hz 常量，不会更改 Windows 桌面刷新率。`fullscreen_vsync` 启用时让全屏
`SyncInterval` 为 1，禁用时为 0。

`fullscreen_refresh_rate = 0` 表示以 `target_framerate` 作为请求的显示器刷新率；非零时
接受 10 到 1000 之间的整数。无论哪种写法都只是请求值，不保证存在完全相同的显示
模式。MOD 会选择当前游戏分辨率和 DXGI 格式下最接近的一档，因此 119.88 Hz、
240.016 Hz 等分数刷新率也是有效模式。

### 请求刷新率与实际刷新率

MOD 无法创造 DXGI 和显卡驱动没有公布的显示模式。可用模式列表取决于显示器 EDID、
分辨率、连接带宽、显卡驱动、像素格式、HDR/色深设置，有时还取决于 DSC。因此，在
其他分辨率或显示设置下可见的某个刷新率，不一定能被当前游戏模式使用。

选择规则是与请求值的绝对差最小。例如，3840x2160 只提供 120.000 和 240.016 Hz，
没有 144 或 165 Hz 模式时：

- 请求 120 Hz 会选择 120.000 Hz；
- 请求 165 Hz 会选择 120.000 Hz，因为两者差 45 Hz，而与 240.016 相差约 75 Hz；
- 请求 240 Hz 会选择 240.016 Hz。

如果两个模式距离相同，则优先选择较高的一档。`UnlockTheFps.log` 中的
`selected ... mode at ... Hz` 才是实际选择结果。

`target_framerate` 始终是游戏的软件帧率上限，而选中的显示模式是 VSync 上限。比如
软件上限为 165 FPS、实际同步模式为 120 Hz 时，VSync 会把呈现速度限制在最多
120 FPS。只有当前显示配置确实公布了 165 Hz 模式，才能实现精确的 165 Hz VSync。

## 全屏垂直同步

实测已经确认：只提前应用内存补丁时，如果显卡驱动遵循游戏设置，独占全屏仍会停留在
60 FPS；之后的进程内 VSync 关闭 Hook 可以达到 120 FPS，证明剩余限制来自全屏呈现
路径。主线版本会 Hook `ResizeTarget` 和 `SetFullscreenState`，通过
`IDXGIOutput::GetDisplayModeList` 枚举显示模式，并在启用全屏 VSync 时保持
`SyncInterval=1`。

当前分辨率没有精确的请求挡位时，MOD 会使用最接近的支持刷新率并写入日志。固定刷新率
显示器如果支持 60 和 144 Hz、但不支持 120 Hz，就无法提供帧节奏完全均匀的传统
120 Hz VSync；VRR 显示器没有同样的帧节奏限制。

DLL 的所有修改都只发生在当前游戏进程中。不通过 ModEngine3 启动官方游戏时，原始
帧率限制和 VSync 行为保持不变。

不要在 Easy Anti-Cheat 或官方在线模式下使用内存补丁 MOD。

## 实现说明

- `DllMain` 只记录模块句柄并启动工作线程；文件读写和扫描在 Windows 加载器锁以外执行。
- 只扫描 PE 文件中具有执行权限的节。
- 同一个签名匹配多个地址时拒绝应用补丁。
- 内存写入使用 `VirtualProtect`、指令缓存刷新和回读验证。

签名也已离线检查本机安装的《艾尔登法环》2.6.2.0 映像：带上下文的帧率锁签名和全屏
60 Hz 签名都只有一个匹配位置。实际帧节奏仍需离线启动游戏测试。如果游戏更新改变了
签名，`UnlockTheFps.log` 会报告找不到目标，而不会向不确定的地址写入数据。

## 许可证

本项目采用 MIT 许可证。项目整合代码与新增 DXGI 代码的版权为
Copyright (c) 2026 YmdElf。根据 MIT 许可证要求，所改编 Luca2040 代码的原始版权和
许可声明会继续保留；其他上游署名见 `THIRD_PARTY_NOTICES.md`。
