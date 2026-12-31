# 潮汐 Dock

Windows 右侧悬浮应用栏。白天、傍晚和夜间各有四种天气场景。双屏分别显示海岸列车与灯塔边的 GPT 龙娘，侧栏和菜单会随场景换色。

**[下载 Rust 4.0.0 · Windows x64](https://github.com/yao56879-ai/TideDock/releases/download/v4.0.0/TideDock-v4.0.0-windows-x64.zip)**　·　[经典版 3.6.1](https://github.com/yao56879-ai/TideDock/releases/download/v3.6.1/TideDock-v3.6.1-windows-x64.zip)　·　[使用指南](使用指南.md)

![主屏的列车与四种天气、三个时段](docs/railway.jpg)

## 快速使用

完整解压便携包，双击 **启动潮汐.cmd**。再次启动可展开侧栏。应用列表支持搜索、拖动、替换、自定义图标与分组。右键侧栏可设置壁纸、天气、系统配色和自动收起。

> 第一次启动会更换桌面背景、联动系统配色，并在有「桌面文件」入口时收起原桌面图标。请预先保留原壁纸。右键选择「退出潮汐 Dock」会恢复由程序收起的图标和调整过的配色，保留最后的壁纸。程序不移动原文件，不配置开机启动。

![白天、傍晚和夜间的右键菜单示意](docs/menu.png)

## 版本与编译

普通用户可直接下载 [Releases](https://github.com/yao56879-ai/TideDock/releases) 中的 Windows x64 ZIP。GitHub 自动生成的 Source code 归档用于自行编译。请保留便携包内的目录结构。

- **[4.0.0 · Rust](rust)** 使用原生 Win32 窗口、GDI+ 与 Windows Shell。使用 Rust 2024 Edition、GNU x64 工具链及 MinGW-w64 的 windres、as 和 dlltool。在 Windows 命令行运行 `rust\build.cmd`，脚本先运行单元测试，再生成发布版。首次构建需要获取 Cargo.lock 锁定的依赖。
- **[3.6.1 · C#](classic)** 基于 Windows Forms 和 .NET Framework。Windows x64 安装 .NET Framework 4.8 及其编译工具后，运行 `classic\build.cmd`。

编译结果放在仓库根目录的 `Dock\TideDock.exe`。请使用单独的工作目录，构建脚本会写入该文件。运行时，`Dock` 与「海岸四时」需保持同级。两版共用单实例信号，切换前先退出上一版。

## 海岸日记

![副屏人物在不同时间与天气下的动作](docs/dragon.jpg)

共 12 组、24 张静态插画。预览示意了 16∶9 主屏与 16∶10 副屏，实际图标根据本机应用而定。壁纸和人物素材包含 AI 辅助生成的内容。

天气与地名服务由 [Open-Meteo](https://open-meteo.com/) 提供。默认城市为杭州，可在右键菜单中更改。仅使用选定城市的中心坐标，地名搜索会提交所输入的查询。不需要天气时可以选择只跟随时间。个人配置、桌面快捷方式和天气缓存不随便携包分发。
