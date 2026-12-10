# Linux 平台兼容性验收

| 优先级 | 目标 | 必要实际验收 | 当前证据 |
| --- | --- | --- | --- |
| P0 商业桌面 | 银河麒麟桌面含 V11、统信 UOS 桌面、中科方德桌面、红旗 Linux 桌面 | 识别和强制离线、适用原生包安装升级卸载、实际输入法和桌面 | 发行版标识样本或可信专用文件。红旗 V11 仍缺具体 ID 样本。桌面实机未验收 |
| P0 社区桌面 | openKylin、deepin、Ubuntu Kylin | 确认分类、默认联网且支持主动离线、适用原生包与实际输入 | 识别样本、WSL 隔离运行。Deepin 23/25 历史有容器插件和包验收，原生桌面未验收 |
| P1 商业服务器及云平台 | 银河麒麟高级服务器、统信服务器、麒麟信安、中兴新支点、凝思、CTyunOS、腾讯云 Linux、浪潮 KOS、已核实的 openEuler 或 Anolis 商业衍生版及其他商业系统 | 身份及离线策略、适用 ABI 和实际运行能力，按系统用途选择必要测试 | 发行版输出、厂商文件或 release RPM。WSL 使用 KOS 样本验证 CLI 边界，未运行 KOS 本身 |
| P1 社区服务器 | openEuler、Anolis OS、OpenCloudOS | 身份、默认联网、管理员标记及本地操作 | 发行版输出、发行包或官方文档，隔离识别已覆盖 |
| P2 工业／嵌入式 | 银河麒麟工业、麒麟信安嵌入式和实时 Linux、中兴新支点实时 Linux、已核实的其他工业 Linux | 确认 Linux 内核、具体版本识别、相应策略及实用能力 | 独立变体缺专门样本时待取样，按部署身份使用管理员标记 |
| 对照与架构 | Ubuntu、Debian、Fedora、RHEL、Arch Linux；Linux AMD64 / ARM64；保持 Windows AMD64、macOS ARM64 和现有 macOS Intel 交付目标 | 正常策略不误禁，真实改动对应的回归及原有门禁 | 普通 Linux 对照样本及 Ubuntu WSL。验收以各 PR 的具体 HEAD 为准 |

## 可复核证据

- 商业信创与社区版运行策略已合入个人主干。主干 CI 验证 Deepin 23/25 候选包、输入按键、GTK 冒烟及社区默认联网。真实国产桌面与 Chromium 的原生 Wayland、XWayland 系统集成仍待独立验收。[主干 CI](https://github.com/OrekiDawson/WowType/actions/runs/48487732949)
- 安装器的显式离线事务已在 Ubuntu WSL 通过 120 项回归。个人 Fork 的首次安装策略在隔离挂载与网络命名空间中另验商业 ID、社区默认策略、管理员标记、可写标记及包目标冲突。它仍在专属分支，等待通用安装变更成为交付基线。[上游安装](https://github.com/Gloridust/WowType/pull/348) · [个人安装策略](https://github.com/OrekiDawson/WowType/tree/codex/installer-commercial-offline)
- 安装分支 `106cf70` 修复了首次启用时 Fcitx 5 保存配置可能丢失其他输入法的问题。使用 WSL 内隔离的 Fcitx 5.1.19、D-Bus 和实际 WowType 插件验证，活动和非活动分组存在暂不可用的输入法时，原配置与备份逐字节一致。各组配置正常时，只在当前分组新增 WowType。GTK 自检通过。个人安装策略分支 `4650493` 继承修复，121 项安装脚本回归通过。此处验证服务与配置行为，真实桌面输入仍按平台验收。[安装分支 CI](https://github.com/OrekiDawson/WowType/actions/runs/48501858351)
- 使用真实发行词库构建 Ubuntu 26.04 AMD64 DEB，从解包的 GTK 程序在隐藏系统 CJK 字体的 Xvfb 会话中验证内嵌 MiSans、繁简和生僻字、日文、韩文、Emoji 混排，以及社区默认联网状态。解包验收独立于真实桌面中的安装和输入法系统集成。[字体分支](https://github.com/OrekiDawson/WowType/tree/codex/bundled-gui-fonts)
- 统一设置中心 `1c9b36b` 的前端生产构建通过。使用 WebKitGTK 2.52、Xvfb、模拟 Tauri IPC 和合成事件验证候选键、组字结束后的 229 兼容事件、刷新时保留输入及选区、自定义词表单和快捷键确认。GTK 设置 GUI 回归通过，覆盖 libadwaita 1.5 和 1.9 中从确认框取消模型下载。实际 IME 的组字、候选确认和取消仍待使用实体键盘验收。[对应 CI](https://github.com/OrekiDawson/WowType/actions/runs/48497807211)
- `3e40fa4` 修复保存上一条自定义词的回调清空下一次组字的问题。WebKitGTK 开发回归复现旧行为，修复后验证保存返回时保留原输入及焦点、下一条词可提交、普通保存后清空表单。完整 CI 通过。[当前 CI](https://github.com/OrekiDawson/WowType/actions/runs/48498991700)
- 设置中心 `8e57e0b` 修复长按 Enter 确认候选后，重复按键误触发设置搜索跳转的问题。Ubuntu AMD64 虚拟机的 WebKitGTK 2.52 在 Xvfb 中使用合成组字事件复现问题，修复后验证同一次按压不跳转、松键后可正常确认搜索，以及自定义词保存、候选操作和快捷键录入。真实键盘和桌面输入法仍需验收。[设置中心 PR](https://github.com/Gloridust/WowType/pull/345)
- 设置中心 `41d39a7` 进一步区分主键盘 Enter 和数字键盘 Enter，并在清理已保存词条草稿时保留编码输入框焦点。WebKitGTK 2.52 复现两项问题，修复后通过搜索、组字提交、草稿清理和快捷键录入回归。Windows 主机上的 TypeScript 检查和 Vite 生产构建通过，实体键盘组合仍待正式验收。[设置中心 PR](https://github.com/Gloridust/WowType/pull/345)
- Windows 11 AMD64 使用 Tauri 生产协议构建 `3e40fa4` 的原生设置程序，已在可执行文件中核对内嵌脚本与当次 Vite 产物逐字节一致。SHA-256 为 `f9e72dd279445a64235e1de46802d38e114f55a02473ab2944b899af24b6b1d4`。Windows WebView2 实际组字与实体键盘验收仍待进行。
- 设置中心上游提交 `a862f00` 将发行版策略留给 Fork。Windows 设置后端 32 项、Ubuntu WSL 更新 15 项及 GTK 设置回归通过。WebKitGTK 开发回归确认组字取消后清除已保存的草稿，最终上屏内容仍保留。GTK 回归未运行缺少同步程序的跨设备剪贴板服务用例。真实键盘及原生桌面验收仍待进行。[上游设置中心](https://github.com/Gloridust/WowType/pull/345) · [CI](https://github.com/OrekiDawson/WowType/actions/runs/48507741504)
- Windows x64 统一设置中心预览包提交 `e0b2fbb`。在隔离环境中验证 Inno 和 PowerShell 的安装、重复安装、卸载及快捷方式。已安装的 WebView2 预览读取原生更新入口版本并实际写入工具栏设置。安装夹具使用已构建的 0.7.18 原生程序和词库，隔离了系统 TSF 注册。正式 CI 及实体键盘验收仍待完成。[预览包 CI](https://github.com/OrekiDawson/WowType/actions/runs/48525920530)
- Windows 预览包 `720df4b` 的 PowerShell 5.1 隔离验收检查实际快捷方式目标、工作目录、重复安装及卸载。安装分支 `98c4d9a` 验证复制预览程序失败时回滚，及 Inno 遇到文件被占用时保留三个旧程序。联调分支 `3f44cbe` 的 PowerShell 回归也覆盖字体拷贝失败。当前 Windows CI 仍须核对适用的正式安装路径。[预览包 CI](https://github.com/OrekiDawson/WowType/actions/runs/48529164609) · [安装分支 CI](https://github.com/OrekiDawson/WowType/actions/runs/48530237933)
- 预览包 `2d15e32` 复用安装分支的 Inno 回滚。Windows AMD64 隔离回归验证预览程序被占用时恢复三个旧程序，换装普通包失败时保留预览程序和快捷方式，重试成功后移除预览入口。设置中心和安装分支 `cded712` 均在 Windows PowerShell 5.1 验证快捷方式同名目录保全、原生设置入口和卸载。隔离回归未修改系统 TSF 注册。[设置中心 CI](https://github.com/OrekiDawson/WowType/actions/runs/48535870965) · [安装分支 CI](https://github.com/OrekiDawson/WowType/actions/runs/48536119216)
- 设置中心 `b48bfc0` 保存时仍规范化词条和编码，清理前按提交时的原始文本比较。WebKitGTK 2.52 回归确认保存返回期间新上屏的全角空格不会被清除。Windows AMD64 上的 Inno 6.7.4 故障注入验证，设置中心 `dbe7ec6` 和安装分支 `52bbd8a` 跳过词库复制时恢复旧词库，其他文件照常安装。预览占用中止和成功换装普通包的回归也已通过。[设置中心 CI](https://github.com/OrekiDawson/WowType/actions/runs/48538308428) · [安装分支 CI](https://github.com/OrekiDawson/WowType/actions/runs/48538617029)
- Windows AMD64 Inno 6.7.4 隔离测试在安装分支 `cedbf68` 和设置中心 `5f39394` 中跳过新版 DLL 的复制，验证旧 DLL 仍在、日志报告 TSF 注册未完成、安装程序以 101 退出。此回归验证失败反馈，实际系统注册仍按 Windows 原生验收。[设置中心 CI](https://github.com/OrekiDawson/WowType/actions/runs/48539901874)
- 个人设置联调提交 `4e7db31` 继承个人主干的完整离线能力。策略 7 项、更新桥接 19 项、Windows 设置后端 33 项通过。使用实际策略工具验证 GTK 普通启动和策略延迟时的页面及离线开关。WebKitGTK 模拟接口分别验证系统强制离线、用户主动离线和策略不可用时禁用手动更新并解释原因。[个人设置联调分支](https://github.com/OrekiDawson/WowType/tree/codex/settings-commercial-offline)
- 候选窗主题提交 `2d35d96` 通过 Windows 和 Ubuntu WSL 的 6 项主题解析测试。Windows AMD64 TSF DLL 构建及原生按键测试通过。隔离桌面使用实际候选窗验证系统主题事件触发重绘，应用覆盖和固定主题不受系统切换影响，候选页与选中位置保留。此项使用隔离的注册表和测试窗口。macOS 原生桌面的应用切换与覆盖仍待验收。[候选窗主题](https://github.com/Gloridust/WowType/pull/355) · [CI](https://github.com/OrekiDawson/WowType/actions/runs/48510291186)
- Windows 11 AMD64 上的 MiSans 分支 `7f20701` 已构建 TSF DLL、设置程序、便携 ZIP 与 Inno 安装包，原生输入法测试程序通过。DirectWrite 候选渲染探针读到 MiSans，并检查 MiSans L3 生僻字和 Noto Sans CJK 日语、韩语回退。ZIP 内容与暂存文件及许可证一致，SHA-256 为 `a4e5add71bacafefdd4fcf2f325f3a6169a0a1115eeb106d275b03949de1ae7`。Inno 安装包 SHA-256 为 `04ca171f0444166953a4705775e6b406923cd37320575e5bc30d9495ebd7e55f`。未在宿主机安装，实际 TSF 输入、IME 切换及候选定位仍待验收。[字体分支](https://github.com/OrekiDawson/WowType/tree/codex/bundled-gui-fonts)

## 桌面验收路径

常用开发基线为 Debian 13 KDE 实机，按变更验证 Wayland、X11 与代表性应用。共享功能另在 Windows 实机验证；两台设备使用独立工作树，证据关联同一提交或 PR HEAD。WSL 记录保留为开发回归证据。

- 在已有支持和实际系统提供的范围内，验证安装、首次启用、升级、卸载及个人数据保留。使用发行版原生包管理器，记录具体包、签名或校验及 ABI。按实际可用的 Fcitx5、IBus 等输入法框架记录结果，无现有实现的组合明确标注。
- 选择 KDE Plasma、GNOME、DDE、UKUI 的真实代表环境，记录系统版本、架构、桌面、输入法框架、缩放、显示协议及目标应用版本。代表环境须覆盖 X11、原生 Wayland 和 XWayland。
- Chrome、Chromium、Edge 和 Electron 按可用安装和实际影响检验。原生 Wayland 和 XWayland 分别确认运行路径；两路检查中文预编辑、候选定位、上屏、焦点切换、高 DPI。保留用户浏览器启动参数，记录临时测试环境设置。
- 社区及普通 Linux 保留正常更新、翻译、跨设备同步和远程备份能力及原默认开关。在已识别商业版和有管理员标记的场景中，验证旧配置、手动与后台入口在 DNS、IP 回环、局域网、公网、服务监听及启动网络子进程前被拒绝，正常的输入、词库、Unix Socket、D-Bus、Wayland、X11 本地 IPC 可用。通过系统调用追踪等有效观测检验真实路径。
- 样本／单测、发行包提取、模拟标识的隔离环境、容器、真实镜像启动、真实桌面分开记证。缺少授权镜像、桌面或适用安装包时记录 BLOCKED 或 NOT RUN，注明待补的证据。按需求选真实代表组合，避免对无关系统重复运行。

## 输入法与桌面协议兼容

本节覆盖 WowType 作为输入法在宿主应用中的表现，以及 WowType 自有编辑界面接受系统输入法输入的表现。分别记录使用的引擎、文本控件、输入框架和显示协议。

- Linux 的宿主生态覆盖 KDE Plasma、GNOME、Xfce、Cinnamon、LXQt、Deepin DDE 和 UKUI 的 GTK 与 Qt 应用。按实际会话及应用后端验证原生 Wayland、X11/XIM 与 XWayland，优先原生 Wayland；必要时提供应用级兼容路径。安装器与 WowType 不默认强制 X11，不擅改系统输入法、全局环境变量、浏览器参数或桌面会话。参考 [Fcitx 官方 Wayland 说明](https://fcitx-im.org/wiki/Using_Fcitx_5_on_Wayland)。
- Fcitx5 按现有 Linux 插件交付。当前源码没有 WowType 的原生 IBus 或 Fcitx4 插件；两者的引擎适配与设置界面作为客户端使用宿主输入法的互操作分别记录。Windows 使用原生 TSF，验证适用的 IMM32 客户端互操作以及与微软拼音、第三方输入法共存切换。macOS 使用 InputMethodKit，验证系统和第三方输入源、切换及作用域。Android 与 Web 界面若随既有路线交付，分别验证系统 IME、软键盘 Insets、输入区滚动，以及浏览器实际组合事件。
- Linux 正式代表矩阵至少包含 KDE Plasma 原生 Wayland、KDE Plasma X11、GNOME Wayland。记录 Fcitx5、IBus 及适用的 Fcitx4、GTK、Qt、WebKitGTK／Chromium 的版本和实际输入通道。另核对宿主支持的 XWayland 与 X11/XIM。Chromium 系浏览器和 Electron 的原生 Wayland、XWayland 分开验证，包含输入预编辑、候选定位、上屏和切换焦点。Windows 11 和 macOS 也按实际使用路径分别验收。
- 输入交互至少覆盖拼音预编辑、Enter 确认、候选数字、空格、方向键、Esc、撤销、中英文与输入源切换、简体与繁体、Unicode、生僻字、Emoji、光标、选区和多行编辑。日语、韩语组字通过系统输入源或真实可用方式验证共存，按实际产品能力记录输入方案。验收包含密码框等实际敏感场景的现有能力门禁、高 DPI、分数缩放和跨显示器候选位置。
- 真实桌面验收由操作者使用目标系统中的实际输入法、输入真实预编辑并选择候选。WSLg 可用于开发验证，直接注入文本、模拟按键、单测、无头窗口、容器和静态截图各自作为辅助证据。记录版本、提交、宿主、窗口协议、输入法、应用、DPI 及实测动作，不以其中任一种辅助证据标记完整输入通过。

## 独立交付条目

| 待建 Issue | 交付条件 |
| --- | --- |
| 国产 Linux 专用安装包与离线事务 | 每个实际目标有可追溯的原生包及校验，离线介质安装、升级、卸载成功，个人数据保留，社区共用包默认联网 |
| 国产 Linux ABI 与输入法框架 | 确认目标架构、依赖及框架基线，现有插件可安装加载，平台差异有独立可审查的最小修复 |
| Chromium 系输入兼容 | 实机分别验证原生 Wayland 与 XWayland；复现、修复和记录候选定位、焦点及中文上屏 |
| 国产 Linux 原生桌面验收 | 使用真实镜像，按上述代表桌面验证输入、候选、设置、离线与本地 IPC；缺少环境的组合单独列出 |

**P0 项目级界面字体。** 所有自有界面采用 MiSans Variable；简体用 MiSans，繁体用 MiSans TC Variable，MiSans L3 回退生僻汉字，Noto Sans CJK 兜底。代码和终端使用 JetBrains Mono，图标使用 Material Symbols Rounded。正文 400，选中及必要标题 500，重要标题按需 600。使用小米官方原始字体，构建锁定来源和 SHA-256，支持缓存和离线重建。正式包内私有加载，包含许可证及关于页署名。不把 MiSans 原始字体提交源仓库，不裁剪、不修改、不单独分发，不依赖系统 CJK 或运行时下载。应用原生控件可保持平台适配。详见[字体资源规范](字体资源规范.md)。

## WSLg 辅助验收

WSL2 + WSLg 开发验证可覆盖 Rust、GTK、MD3、字体、界面语言、发行版标识模拟及打包。正式 Linux 输入法兼容性以真实桌面或完整虚拟机中的 Fcitx5、IBus、候选定位和 Chromium 两条显示路径为准。字体需额外使用无系统 CJK 的隔离配置验证。
