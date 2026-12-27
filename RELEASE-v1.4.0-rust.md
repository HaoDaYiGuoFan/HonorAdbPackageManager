# HonorAdbPackageManager v1.4.0-rust（Rust 原生重写版）

**免 ROOT 管理荣耀 MagicOS 手机的应用包** —— 读取全部应用包名并匹配内置中文知识库（名称 / 功能 / 风险），系统包一键停用还原、第三方包卸载、核心组件智能拦截、APK 备份；内置「快速工具箱」「动画调节 / 功能」快捷设置、「手机性能监测」与「应用详情（权限 / 存储 / 流量 / 启动控制）」。

本版本是原 .NET 10 + WPF 版 `HonorAdbPackageManager`（v1.4.0-r21）的 **Rust 原生重写**：保留原版中文文案、选项卡、交互流程与 `Data/*.json` 数据格式，**单个原生 exe 内嵌 ADB 37.0.1、知识库 1250 条与恶意特征库 23 条，无需安装 .NET 或任何运行库**。

[![Rust](https://img.shields.io/badge/Rust-1.81%2B-orange)](#) [![GUI](https://img.shields.io/badge/UI-eframe%20%7C%20egui%20(glow)-blue)](#) [![Platform](https://img.shields.io/badge/OS-Windows%2010%2F11%20x64-success)](#) [![ADB](https://img.shields.io/badge/ADB-platform--tools%2037.0.1-orange)](#) [![Knowledge](https://img.shields.io/badge/知识库-1250%20条-informational)](#) [![Malware](https://img.shields.io/badge/恶意特征-23%20条-red)](#)

> ⚠️ 本工具为 ADB 调试辅助，**非 ROOT 工具**。系统包仅停用不删除；操作前建议备份手机数据；禁用核心组件可能导致设备异常（工具已默认拦截）。

---

## 📥 下载

| 文件 | 大小 | 说明 |
| --- | --- | --- |
| `HonorAdbPackageManager-v1.4.0-rust-single.zip` | 7,319,275 字节（6.98 MB） | **单文件版**：仅含 `HonorAdbPackageManager.exe` 与 `README.md`（2 个文件），解压后双击 exe 即用 |
| `HonorAdbPackageManager-v1.4.0-rust.zip` | 11,540,245 字节（11.01 MB） | **便携目录版**：exe + `adb\` + 可编辑 `Data\` + `README.md`（8 个文件），与原版 WPF 目录结构一致 |

主程序 `HonorAdbPackageManager.exe`（15,434,752 字节）SHA256：

```text
FB5221D48A5FBB6410A6E84D4F406389FADE1C22923076ED6B4C93CBF7266003
```

ZIP 校验值：

| 文件 | SHA256 |
| --- | --- |
| `HonorAdbPackageManager-v1.4.0-rust-single.zip` | `2B5A043967276C18AAC104C5EB234C8282D0F6DE463ACEF586937C057081E685` |
| `HonorAdbPackageManager-v1.4.0-rust.zip` | `19F41644DB99E7153280DBDE33829EC193EBEDE8E1C7E6C8AFF8EF625C766419` |

```powershell
Get-FileHash .\HonorAdbPackageManager-v1.4.0-rust-single.zip -Algorithm SHA256
```

系统要求：Windows 10 (1709+) / Windows 11 x64，显卡驱动支持 OpenGL（eframe `glow` 后端）。便携版内 `Data\settings.json` 已重置为空配置 `{ "LastWirelessAddress": "" }`，不含任何本机无线地址或测试数据。

> 单文件版首次启动会自动将内嵌的官方签名 ADB 解压到 `%LOCALAPPDATA%\HonorAdbPackageManager\adb\`，日志、缓存、APK 备份与设置也写入该目录，不在 exe 旁生成任何文件。若在 exe 旁手动放置 `adb\` 或 `Data\*.json`，则优先使用外部文件。

---

## 🆕 Rust 版变化与本次修复

### 从 .NET/WPF 到 Rust 原生

| 项目 | .NET 10 + WPF 版 | Rust 重写版 |
| --- | --- | --- |
| 主程序 | 自包含单目录 + 约 60 MB .NET 运行时 | 单个原生 exe，约 14.7 MB，内嵌 ADB / 双数据库 / 图标 |
| GUI | WPF + MVVM | eframe 0.31 + egui（glow），系统微软雅黑字体、高 DPI manifest，1480×900 / 最小 1180×720 |
| 并发 | Task + Dispatcher | 全部 ADB 操作在后台线程执行，通过 `crossbeam-channel` 消息泵驱动 UI |
| 数据文件 | 外部 JSON 优先 + 内嵌兜底 | 一致：外部 `Data\*.json` 优先，编译内嵌知识库 / 恶意库兜底 |
| 源码规模 | C# / XAML | 27 个 `.rs` 文件，约 11,386 行 |

### 交互与稳定性修复

1. **无线配对输入焦点修复**：`text_input` 与焦点判断原先存在 ID 二次哈希不一致，导致点击「6 位配对码」后焦点被抢回地址框、配对码追加到地址末尾；统一为规范 `text_input_id` 并补充回归测试。
2. **无线失败网络诊断增强**：连接失败时比对电脑实际路由 IPv4 与手机目标 IP，跨网段直接给出「本机 IPv4 / 不在同一网段 / 断开网线或 VPN / AP 隔离」提示，对应手机端「不在同一网络」的场景。
3. **弹窗蒙版可退出**：无线失败提示新增「重新输入地址」按钮，点击弹窗外蒙版或按 Esc / Enter / 确定均可关闭；回归测试确认蒙版不会吞掉卡片内按钮点击。
4. **启动自动检测设备**：程序启动即扫描 `adb devices -l`，与原版行为一致。
5. **应用列表列宽自适应**：11 列按 `base - min` 比例收缩，窄窗口下风险徽章、时间与操作按钮不再被挤压。
6. **权限操作回读校验**：`pm grant/revoke` 与 `appops set` 执行后重新读取 `dumpsys package` / `appops get` 核对真实状态；识别 MagicOS 静默忽略与 `Not revoking` / `Operation not allowed` 等软拒绝，执行中显示进度并禁用开关，无论成功失败都重新加载详情，杜绝「假成功」或看似无响应。
7. **日志与渲染**：日志窗口仅渲染末尾 60,000 字符并标注省略（导出 TXT 仍含完整内容）；性能监测曲线、图例与刻度自适应窗口缩放。

---

## ✨ 功能总览

| 选项卡 | 内容 |
| --- | --- |
| 📋 应用管理 | 设备信息 / 包统计 / 会话记录；11 列包列表（图标、名称、包名、类型、风险、恶意应用、状态、安装时间、知识库条目、功能说明、操作）；排序、搜索（空格分隔多关键词）、类型筛选、隐藏已停用包；停用/卸载/还原双重确认；APK 备份；知识库导入；执行日志 |
| 🧰 快速工具箱 | 荣耀全家桶 / 智慧增值服务 / 系统功能 / 专项功能 / 冗余服务 5 类卡片；「一键停用冗余服务」「还原本会话所有停用」逐项双重确认 |
| ⚙️ 动画调节 | 窗口 / 过渡 / 动画程序时长 3 项缩放，0 / 0.5 / 1 / 1.5 / 2 / 5 预设与自定义值 |
| 🖥️ 功能 | 读取设备信息；亮屏时间、刷新率范围与全局锁定、9 项状态栏图标精简、5 项开发者快捷开关（USB 调试只读保护）；写入前确认 + 写入后回读校验 |
| 📊 手机性能监测 | 电量 / 温度 / SIM 信号 / 网络 / 本月流量；游戏逐秒采样 FPS、电池温度、CPU 温度、CPU 占用与卡顿帧，曲线图 + 摘要 + 双工作表 Excel 导出 |

点击应用名称打开**应用详情**：按保护级别分组的权限开关（内置中文权限备注、启用/停用与失败回滚）、存储空间、流量使用、启动控制与电池优化白名单。

---

## ⌨️ ADB 命令映射

全部操作通过 ADB 官方接口完成，不修改系统分区、不做绕过：

| 界面操作 | 执行命令 |
| --- | --- |
| 卸载第三方应用 | `pm uninstall -k --user 0 <包名>` |
| 停用系统包 / 还原 | `pm disable-user --user 0 <包名>` / `pm enable <包名>` |
| 备份 APK | `adb pull <apk路径> <本地目录>` |
| 权限开关 | `pm grant` / `pm revoke`、`appops set <包名> SYSTEM_ALERT_WINDOW\|WRITE_SETTINGS allow\|deny` |
| 动画 / 功能设置 | `adb shell settings get/put/delete <global\|system\|secure> <key> [value]` |
| 无线连接 / 配对 | `adb connect <IP:端口>`、`adb pair <配对地址> <6位码>` |

**成功判定**：兼容 `Success` 与 Android 12+ 的 `Package xxx new state: disabled-user` 回执；权限操作额外回读真实状态。荣耀新版 MagicOS 的 SPC 保护可能拒绝部分系统包停用，工具如实反馈失败原因。

---

## 🚀 快速开始

1. 下载并解压 `HonorAdbPackageManager-v1.4.0-rust-single.zip`（仅保留 exe）或 `HonorAdbPackageManager-v1.4.0-rust.zip`
2. 双击 `HonorAdbPackageManager.exe`，启动后自动扫描设备与加载知识库
3. 手机开启开发者选项与 **USB 调试**，插线并允许 RSA 授权；无数据线可使用【连接无线 ADB】首次配对后连接
4. 点【拉取全部应用包】，在「应用管理」或「快速工具箱」中操作并双重确认

> 💡 建议流程：**先备份 APK → 再停用观察 1–2 天 → 无异常后保持停用**。停用可随时还原。

---

## 🔨 从源码构建与校验

需要 Windows 10/11 x64、Rust 1.81+（MSVC 工具链）与 Windows SDK（用于 `build.rs` 写入图标与高 DPI manifest）。

```powershell
cd HonorAdbPackageManagerRust
cargo build --release
cargo test --release
```

产物 `target\release\HonorAdbPackageManager.exe` 即为完整单文件程序；仓库内 `dist\` 提供打包好的单文件版与便携目录版。`dev-tools\mock-adb\` 提供仅供本地无真机冒烟测试的模拟 adb（不随发行包发布，可通过 `HONOR_ADB_PATH` 指定）。

---

## ⚠️ 已知限制

1. **非 ROOT 工具**：系统包只能停用（非删除），核心包由知识库拦截；误停用核心组件可能导致设备异常，可用「还原」恢复。
2. **图形后端**：使用 eframe `glow`（OpenGL），需显卡驱动支持；无 GPU 的纯软件远程环境可能无法创建窗口。
3. **ROM 差异**：状态栏图标、开发者开关、刷新率及部分蓝牙权限可能受 MagicOS 私有策略接管或限制；工具写入后回读校验并如实提示失败，不做绕过。
4. **单文件版杀毒提示**：首次运行会释放官方签名的 `adb.exe` 与 DLL，个别杀毒软件可能对「自释放可执行文件」告警，放行即可；也可改用便携目录版。
5. **安装时间 / 恶意库 / 启动控制**：部分 ROM 不输出 `firstInstallTime`（显示 `—`）；恶意特征库仅作命名特征风险提示，不能替代专业安全扫描；MagicOS「自启动 / 关联启动」为私有存储，ADB 不可读。

---

## 📄 免责声明

- 本工具仅供个人学习与设备管理使用，**免费且不内置任何广告**
- 不含 ROOT、解锁、绕过系统限制等功能
- 对系统包的一切操作请先备份；因使用本工具导致的任何数据丢失或设备异常，由使用者自行承担
- 请勿在他人设备上未经允许使用本工具

---

*Rust port of HonorAdbPackageManager · eframe/egui (glow) · platform-tools 37.0.1 · 知识库 1250 条 · 恶意特征 23 条*
