UnlockTheFps 0.4.0
=================

UnlockTheFps 是面向《艾尔登法环》和 ModEngine3 的 64 位原生 MOD。它可以移除游戏的
60 FPS 限制、设置自定义帧率上限，并在独占全屏下实现高刷新率垂直同步。

本 MOD 不修改 NVIDIA 或 AMD 驱动配置。所有修改仅作用于当前由 ModEngine3 启动的游戏
进程。不通过 ModEngine3 启动官方游戏时，原始帧率限制和 VSync 行为保持不变。


运行要求
--------

- 64 位 Windows。
- 《艾尔登法环》。
- 支持原生 DLL、load_early 和 initializer 的 ModEngine3。
- 仅限离线游玩。不要在 Easy Anti-Cheat 或官方在线模式下使用内存补丁 MOD。


安装
----

1. 将 UnlockTheFps 文件夹复制到：

   mods\eldenring\UnlockTheFps

2. 确认 DLL 位于：

   mods\eldenring\UnlockTheFps\UnlockTheFps.dll

3. 在 ModEngine3 使用的《艾尔登法环》TOML 配置中加入：

   [[natives]]
   enabled = true
   load_early = true
   initializer = { function = "unlock_the_fps_init" }
   path = "mods/eldenring/UnlockTheFps/UnlockTheFps.dll"

4. 通过 ModEngine3 启动游戏。


配置
----

编辑 DLL 同级目录下的 UnlockTheFps.ini，然后重新启动游戏。

默认配置：

   [FRAMERATE]
   target_framerate = 120
   unlock_refresh_rate = 1
   fullscreen_vsync = 1
   fullscreen_refresh_rate = 0

target_framerate
  游戏的软件帧率上限。接受 10 到 1000 之间的整数。

unlock_refresh_rate
  移除《艾尔登法环》在全屏模式下强制使用的 60 Hz 值。推荐设为 1。

fullscreen_vsync
  设为 1 时在独占全屏中保留垂直同步。
  设为 0 时只在 MOD 游戏进程中关闭垂直同步，可能出现画面撕裂。

fullscreen_refresh_rate
  设为 0 时使用 target_framerate 作为请求的全屏刷新率。非零值可以单独请求
  10 到 1000 之间的刷新率。

请求值不保证存在完全相同的显示模式。MOD 会从 DXGI 在当前分辨率和像素格式下公布的
模式中选择最接近的一档。例如只有 120 和 240 Hz 时，请求 165 Hz 会选择 120 Hz。
119.88 和 240.016 Hz 等分数刷新率也是有效模式。

实际选择结果会记录在 UnlockTheFps.log 中，例如：

   selected 3840x2160 exclusive-fullscreen mode at 120.000 Hz via ResizeTarget
   (requested 165 Hz)

软件帧率限制与 VSync 上限相互独立。如果 target_framerate 为 165、实际同步模式为
120 Hz，最终呈现速度最多为 120 FPS。CPU、GPU 或游戏场景性能不足时，实际帧率还会
更低。


兼容性与安全提示
----------------

- 不要同时使用另一个帧率解锁 MOD。
- 修改 INI 后必须重新启动游戏；配置不支持热加载。
- 游戏更新可能改变内存签名，届时需要更新 DLL。
- 本 MOD 会修改游戏进程内存。不要在 Easy Anti-Cheat 或官方在线模式下使用。


卸载
----

将 native 配置设为 enabled = false，或从 TOML 中移除 UnlockTheFps 配置块，然后删除
mods\eldenring\UnlockTheFps 文件夹。


致谢与许可证
------------

YmdElf：ModEngine3 DLL 集成、配置、DXGI 全屏模式选择和高刷新率 VSync 支持。

帧率及刷新率签名逻辑改编自 Luca2040 的 EldenRingAutoFPSUnlocker 和 uberhalit 的
EldenRingFpsUnlockAndMore。

本项目采用 MIT 许可证，详见 LICENSE.md 和 THIRD_PARTY_NOTICES.md。
