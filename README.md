# 荣耀 ADB 应用包管理工具（Rust 重写版）

![Rust](https://img.shields.io/badge/Rust-1.81%2B-orange) ![GUI](https://img.shields.io/badge/UI-eframe%20%7C%20egui%20(glow)-blue) ![Platform](https://img.shields.io/badge/OS-Windows%2010%2F11%20x64-success) ![ADB](https://img.shields.io/badge/ADB-platform--tools%2037.0.1-orange) ![Knowledge](https://img.shields.io/badge/知识库-1250%20条-informational) ![Malware](https://img.shields.io/badge/恶意特征-23%20条-red)

**免 ROOT 管理荣耀 MagicOS 手机的应用包**：读取全部应用包名，自动匹配内置中文知识库显示中文名称、功能说明与风险等级；系统包一键停用 / 还原，第三方包卸载，核心组件智能拦截，APK 一键备份；内置「快速工具箱」批量操作页、「动画调节 / 功能」快捷设置页与「手机性能监测」页。

本项目是原 .NET 10 + WPF 版 `HonorAdbPackageManager`（v1.4.0-r21）的 **Rust 原生重写版**：保留原版全部界面文案、选项卡、交互流程与 `Data/*.json` 数据格式；单个原生 exe 内嵌 ADB 与双数据库（约 14.7 MB），**目标电脑无需安装 .NET 运行时**。

> ⚠️ **使用前必读**：本工具为 ADB 调试辅助，**非 ROOT 工具**。系统包仅停用不删除；操作前建议备份手机数据；禁用核心组件可能导致设备异常（工具已默认拦截）。

---

## 📥 发行包

提供两种形态，**使用同一份 exe**（已内嵌 ADB 37.0.1、知识库 1250 条与恶意特征库 23 条）：

| 文件 | 说明 |
| --- | --- |
| `HonorAdbPackageManager-v1.4.0-rust-single.zip` | **单文件版**：压缩包内仅 `HonorAdbPackageManager.exe`（约 14.7 MB），解压到任意目录双击即用；首次运行自动把内置 ADB 解压到 `%LOCALAPPDATA%\HonorAdbPackageManager\adb\`，日志 / 缓存 / 备份 / 无线地址也保存在该目录，不污染 exe 所在位置 |
| `HonorAdbPackageManager-v1.4.0-rust.zip` | **便携目录版**：exe + `adb\` + `Data\`（可直接编辑 JSON 知识库 / 恶意库，方便替换 ADB），与原版 WPF 目录结构一致 |

主程序 `HonorAdbPackageManager.exe`（15,434,752 字节）SHA256：

```text
FB5221D48A5FBB6410A6E84D4F406389FADE1C22923076ED6B4C93CBF7266003
```

系统要求：Windows 10 (1709+) / Windows 11 x64，且显卡驱动支持 OpenGL（eframe `glow` 渲染后端）。发行包内 `Data\settings.json` 为重置后的空配置 `{ "LastWirelessAddress": "" }`，不含任何本机无线地址。

---

## ✨ 功能总览

| 特性 | 说明 |
| --- | --- |
| 📦 全量包读取 | `pm list packages -f / -s / -3 / -d` 合并 + `dumpsys package` 并发解析；列出图标、应用名、包名、类型、风险等级、恶意应用、当前状态、安装时间、知识库条目、功能说明与操作按钮 11 列 |
| 🧠 中文知识库 | `Data/HonorPackageDb.json` 1250 条（安全 / 低风险 / 高风险 / 禁止操作），外部文件优先、编译内嵌数据库兜底；可直接编辑 JSON 或用界面【导入外部知识库】合并 |
| 🛡️ 恶意应用提示 | `Data/MaliciousPackageDb.json` 23 条命名特征；命中后以红色 / 橙色徽章与整行底色提示，悬停查看风险说明（仅作风险提示，不构成定性结论） |
| 🏷️ 分级保护 | 第三方可卸载 / 系统可停用 / 核心系统禁止操作（按钮灰化）；未知应用操作前强制高危二次确认 |
| 🔐 双重确认 | 停用 / 卸载须先勾选「我已知晓风险，确认执行」，再经最终确认弹窗；弹窗列出具体包名、风险与将执行的 `pm` 命令 |
| 🔍 应用详情 | 点击应用名称打开：按保护级别分组的权限开关（含中文权限备注、启用/停用与失败回滚）、存储空间、流量使用、启动控制与电池优化白名单 |
| 💾 APK 备份 | 【备份选中 APK】通过 `adb pull` 保存到 `Backup\{设备序列号}\`；卸载前建议先备份 |
| 📶 无线 ADB | 地址记忆（`Data\settings.json`）、连接失败智能诊断（含本机/手机同网段判断与 VPN/AP 隔离提示）、`adb pair` 配对码弹窗及配对后自动重连、多设备选择 |
| 🧰 快速工具箱 | 5 类彩色分类卡片（荣耀全家桶 / 智慧增值服务 / 系统功能 / 专项功能 / 冗余服务），批量操作条「一键停用冗余服务」「还原本会话所有停用」，逐项双重确认 |
| ⚙️ 动画调节 | 窗口 / 过渡 / 动画程序时长 3 项缩放，预设 0 / 0.5 / 1 / 1.5 / 2 / 5 及自定义值，写入前确认、即时生效 |
| 🖥️ 功能设置 | 读取设备信息与分辨率 / 刷新率，亮屏时间、刷新率范围与全局锁定、9 项状态栏图标精简、5 项开发者快捷开关（USB 调试只读保护）；写入后自动回读校验 |
| 📊 手机性能监测 | 电量 / 温度 / SIM 信号 / 网络 / 本月流量状态；游戏逐秒采样 FPS、电池温度、CPU 温度、CPU 占用与卡顿帧，曲线图 + 摘要 + 导出双工作表 Excel（`.xlsx`） |
| 📜 实时日志 | 所有 ADB 命令及 stdout / stderr 实时写入会话日志并可导出 TXT；界面仅显示末尾 60,000 字符以免卡顿，导出仍含完整内容 |
| 🖱️ 免安装运行 | 单文件原生 exe 内嵌 ADB 37.0.1 + 双数据库，无需 .NET、无需任何附属文件；也兼容 Portable 目录结构以便自行编辑数据与替换 ADB |

---

## 🖼️ 主界面一览

启动后自动扫描 ADB 设备并读取内置知识库。顶部为常驻风险提示条与工具栏：

`刷新设备` · `连接无线 ADB` · `断开连接` · `拉取全部应用包` · `备份选中 APK` · `导入外部知识库` · `执行日志` · 实时搜索（空格分隔多关键词）· 类型筛选（全部 / 第三方 / 系统 / 核心系统）· 隐藏已停用包

五个选项卡：**应用管理** · **快速工具箱** · **动画调节** · **功能** · **手机性能监测**（未检测到在线设备时置灰）。

### 📋 应用管理

- **左侧面板**：ADB 路径、设备连接状态、型号 / 品牌 / MagicOS / Android / SDK、包统计（全部 / 已启用 / 已停用 / 未知应用）、本次会话操作记录
- **右侧列表**：11 列（图标 / 应用名称 / 包名 / 类型 / 风险等级 / 恶意应用 / 当前状态 / 安装时间 / 知识库条目 / 功能说明 / 操作），点击列头排序，行高固定、纵向虚拟化滚动，窄窗口按比例收缩列宽
- **操作按钮**：核心包灰显「禁止操作」；已停用包显示「还原启用」；第三方可停用包显示「停用 / 卸载」；卸载后的包显示「无法还原」
- **底部详情面板**：选中条目可查看版本、APK 路径与本次会话操作历史；点击应用名称打开完整详情弹窗

### 🧰 快速工具箱

分类卡片与主列表状态实时联动（已启用→停用/卸载、已停用→还原、未安装→灰显、核心包→红色禁止）；「一键停用冗余服务」会先列出全部目标包再逐个双重确认。

### ⚙️ 动画调节 / 功能

两个设置页共享设备连接，可点【读取设备信息】查询系统当前值；全部修改通过官方 `adb shell settings get/put/delete` 完成，写入前弹确认、写入后立即回读校验，不做任何系统限制绕过。部分 MagicOS 机型会接管刷新率等私有键，回读不一致时会如实提示失败。

### 📊 手机性能监测

进入游戏后点击【开始统计】每秒采样一次（帧率取自 `SurfaceFlinger` 图层帧时间戳；CPU 占用为游戏进程全部线程的多核合计，可超过 100%）；【结束统计】显示摘要并【导出 Excel】。`CPU 占用 / 温度 / FPS / 卡顿帧` 曲线与图例均单独绘制，窗口缩放时自适应。

---

## ⌨️ ADB 命令映射

全部操作通过 ADB 官方接口完成，不修改系统分区、不做绕过：

| 界面操作 | 执行命令 |
| --- | --- |
| 卸载第三方应用 | `pm uninstall -k --user 0 <包名>` |
| 停用系统包 | `pm disable-user --user 0 <包名>` |
| 还原启用 | `pm enable <包名>` |
| 备份 APK | `adb pull <apk路径> <本地目录>` |
| 权限开关 | `pm grant` / `pm revoke`、`appops set <包名> SYSTEM_ALERT_WINDOW\|WRITE_SETTINGS allow\|deny` |
| 动画 / 功能设置 | `adb shell settings get/put/delete <global\|system\|secure> <key> [value]` |

**成功判定兼容**：老系统返回 `Success`，Android 12+ 返回 `Package xxx new state: disabled-user`，工具均正确识别。荣耀新版 MagicOS 的 SPC 保护可能拒绝部分系统包停用（Permission Denial / SecurityException），属系统限制，工具如实反馈失败原因。

---

## 🚀 快速开始

1. 解压任一发行包到任意目录（**免安装，无需 .NET 环境**）；单文件版只需保留 `HonorAdbPackageManager.exe`
2. 双击 `HonorAdbPackageManager.exe`；程序启动后自动检测 `adb\adb.exe` 与已连接设备
3. 手机：设置 → 关于手机 → 连点版本号 7 次开启开发者选项 → 打开 **USB 调试**
4. 插上 USB 线，手机弹出『允许 USB 调试』点**允许**
5. 程序中点【刷新设备】→ 设备就绪后点【拉取全部应用包】，等待列表加载完成
6. 在「应用管理」或「快速工具箱」中操作，按提示双重确认

> 💡 建议流程：**先备份 APK → 再停用观察 1–2 天 → 无异常后保持停用**。停用可随时还原，是比卸载更安全的选择。

无数据线时点【连接无线 ADB】：在手机「无线调试 → 使用配对码配对设备」首次配对一次，以后输入手机显示的 `IP:端口` 即可连接；连接地址会自动记住。

---

## 🗂️ 目录结构

**便携目录版**（exe 旁存在 `adb\` 或 `Data\` 时启用，所有读写均基于 exe 所在目录，不写入注册表）：

```text
HonorAdbPackageManager-v1.4.0-rust/
├─ HonorAdbPackageManager.exe   # 主程序（已内嵌 ADB 与双数据库）
├─ adb/                         # ADB 37.0.1（adb.exe / AdbWinApi.dll / AdbWinUsbApi.dll）
├─ Data/
│  ├─ HonorPackageDb.json       # 应用中文知识库 1250 条（可编辑，重启生效）
│  ├─ MaliciousPackageDb.json   # 恶意应用特征库 23 条（可编辑，重启生效）
│  └─ settings.json             # 本地设置（无线 ADB 地址记忆）
├─ Cache/icons/                 # 应用图标缓存（可随时清空，自动生成）
├─ Backup/{设备序列号}/          # APK 备份目录（按需生成）
└─ Logs/                        # 会话日志 TXT（自动按时间戳生成）
```

**单文件版**（exe 旁没有任何附属文件时启用）：exe 内已打包 ADB 三件套与两份 JSON 数据库，首次启动自动解压 ADB 到 `%LOCALAPPDATA%\HonorAdbPackageManager\adb\`，并在同目录下创建 `Data`、`Cache`、`Backup`、`Logs`；若在 exe 旁手动放置 `Data\*.json` 或 `adb\`，会优先使用外部文件。

`HONOR_ADB_PATH` 环境变量可覆盖 ADB 路径（指向任意可执行文件），便于测试或改用其他版本 platform-tools；未设置时优先使用 exe 旁的 `adb\adb.exe`，单文件模式使用解压出来的内置 ADB。

---

## 🛠️ 从源码构建

需要 **Windows 10/11 x64**、Rust 1.81+（推荐通过 [rustup](https://rustup.rs/) 安装 MSVC 工具链）与 Windows SDK（用于 `build.rs` 写入 exe 图标与高 DPI manifest）。

```powershell
cd HonorAdbPackageManagerRust
cargo build --release
cargo test --release
```

产物为 `target\release\HonorAdbPackageManager.exe`，**本身即为单文件完整可执行程序**（内嵌 ADB 与双数据库，可独立复制运行）。若需要可编辑知识库 / 替换 ADB 的便携目录，把 exe 与仓库内 `adb\`、`Data\` 复制到同一目录即可；现成发行包位于 `dist\HonorAdbPackageManager-v1.4.0-rust`（便携目录版）与 `dist\HonorAdbPackageManager-v1.4.0-rust-single`（单文件版）。

技术栈：Rust 2021 / eframe 0.31 + egui（glow 后端，中文字体从系统 `C:\Windows\Fonts` 加载）/ `rfd`（文件对话框）/ `serde_json` / `chrono` / `regex` / `zip` / `crossbeam-channel`（ADB 操作全部在后台线程执行，UI 仅轮询消息）。

`dev-tools\mock-adb\` 提供仅供本地冒烟测试用的模拟 adb（不作为发行内容），设置 `HONOR_ADB_PATH` 指向 `mock_adb.exe` 即可在无真机时演练设备检测、包列表、详情、设置与监测流程：

```powershell
cd dev-tools\mock-adb
rustc -O main.rs -o mock_adb.exe
$env:HONOR_ADB_PATH = (Resolve-Path .\mock_adb.exe).Path
```

---

## ⚠️ 已知限制

1. **非 ROOT 工具**：系统包只能停用（非删除），核心包由知识库拦截；误停用核心组件可能导致设备异常，可用「还原」恢复。
2. **图形后端**：使用 eframe `glow`（OpenGL），需显卡驱动支持；无 GPU 的纯软件远程环境可能无法创建窗口。
3. **状态栏图标 / 开发者开关 / 刷新率**：不同 MagicOS 版本的私有设置键存在差异，写入前建议先「读取设备信息」核对；部分 ROM 会忽略或接管某些键，工具会以回读校验结果如实提示。
4. **安装时间**：部分厂商 ROM 的 `dumpsys package` 不输出 `firstInstallTime`，此时显示 `—`。
5. **恶意应用库**：基于公开命名特征的提示，不能替代专业安全扫描；误报请以安全厂商结论为准。
6. **启动控制**：MagicOS「自启动 / 关联启动」存于系统私有存储，ADB 不可读，详情弹窗如实标注并以 Android 标准层等效项呈现。
7. **无线 ADB**：首次连接需在手机上授权 USB 调试与无线调试；地址仅保存在本机 `Data\settings.json`，发行包内已重置为空。

---

## ❓ FAQ

**Q：与原 .NET/WPF 版有什么差异？**
A：界面布局、中文文案、数据文件与 ADB 命令保持一致，改为 Rust 单 exe、无需 .NET 运行时；界面采用 egui 即时模式绘制，默认窗口 1480×900、最小 1180×720，并支持高 DPI。

**Q：提示未找到 adb.exe？**
A：单文件版会自动解压内置 ADB 到 `%LOCALAPPDATA%\HonorAdbPackageManager\adb\`；便携目录版请确保 `adb\adb.exe` 与 exe 在同一目录。也可用 `HONOR_ADB_PATH` 指定 ADB 路径。

**Q：停用失败，提示 Permission Denial？**
A：荣耀新版 MagicOS 的 SPC 保护拒绝了该请求，属系统限制，工具不做绕过；请选择其他包操作。

**Q：停用后手机哪里异常了怎么办？**
A：筛选「已停用」，找到对应包点【还原启用】即可恢复；所有停用均可通过此方式撤销。

**Q：卸载和停用有什么区别？**
A：停用保留数据、随时一键还原（推荐）；卸载会从当前用户移除第三方应用及其数据，需原 APK 重装。

**Q：如何更新知识库 / 恶意库？**
A：直接编辑程序目录 `Data\HonorPackageDb.json` / `Data\MaliciousPackageDb.json` 后重启程序；外部文件解析失败时自动回退到内嵌版本。

---

## 📄 免责声明

- 本工具仅供个人学习与设备管理使用，**免费且不内置任何广告**
- 不含 ROOT、解锁、绕过系统限制等功能
- 对系统包的一切操作请先备份；因使用本工具导致的任何数据丢失或设备异常，由使用者自行承担
- 请勿在他人设备上未经允许使用本工具

---

*Rust port of HonorAdbPackageManager · eframe/egui (glow) · platform-tools 37.0.1*
