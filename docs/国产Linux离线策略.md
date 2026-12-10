# 国产 Linux 发行版识别与离线策略

## 发行版身份与默认策略

| 分类 | 默认策略 | 范围 |
| --- | --- | --- |
| `COMMERCIAL_XINCHUANG` | 强制离线 | 经核实的国产商业信创发行版及商业衍生版 |
| `OPEN_SOURCE_COMMUNITY` | 允许联网 | openKylin、deepin、openEuler、Anolis OS、Ubuntu Kylin 及已确认的其他社区发行版 |
| `OTHER` | 沿用正常网络策略 | 已识别的其他发行版 |
| `UNKNOWN` | 遵循已有明确策略 | 无法可靠确认身份，默认保留未识别 Linux 的原有行为 |

管理员控制的离线标记优先于四类默认策略。业务层查询共享网络门禁。本地个人离线偏好只能收紧权限，取消偏好后回到系统默认策略。现有远程同步开关、隐私默认值和凭据要求仍适用。

## 识别规则

生产规则维护在 [Rust 发行版注册表](../platform-policy/src/distribution.rs)，证据见 [测试样本库](../platform-policy/tests/os-release/README.md)。仅纳入 Linux 内核发行版。SylixOS、RT-Thread、非 Linux 内核的鸿蒙及其他非 Linux 系统排除。桌面 P0、服务器及云平台 P1、工业及嵌入式 P2 只影响验收优先级。

- 读取 `/etc/os-release`，仅在路径不存在时读 `/usr/lib/os-release`。权限错误、内容异常和断开的符号链接都继续核对厂商文件。同一系统的两个文件不合并。字符串按数据解析，去除成对引号及首尾空白，ID 以 ASCII 小写比较，重复字段使用最后一个值。见 [os-release(5)](https://www.freedesktop.org/software/systemd/man/latest/os-release.html)。
- 精确 ID、可信发行版专用文件及实证的产品版别共同决定身份。可靠的商业产品证据可识别沿用社区 ID 的衍生版。仅有 `ID_LIKE`、社区基线、语言、CPU、时区或通用版别词不足以分类。明确的 ID 不依赖固定版本、SP、构建或架构。同 ID 混用时以实证的厂商文件及版本版别字段区分，不猜测值。参见 [UOS 服务器版别](https://eco.dameng.com/community/post/20240701192420D7Q9WEEOLR4RMAEEMZ)、[UOS 桌面版别](https://github.com/lindexi/CSDNBlog/blob/master/dotnet%208%20%E7%89%88%E6%9C%AC%E4%B8%8E%E9%93%B6%E6%B2%B3%E9%BA%92%E9%BA%9FV10%E5%92%8CUOS%E7%B3%BB%E7%BB%9F%E7%9A%84%20glibc%20%E5%85%BC%E5%AE%B9%E6%80%A7.md)、[Deepin 社区版别](https://github.com/clash-verge-rev/clash-verge-rev/issues/3439)及[银河麒麟标识](https://github.com/xorbitsai/inference/issues/2745)。
- 管理员可部署 `/etc/wowtype/offline-required`。专用离线发行包可带 `/usr/share/wowtype/offline-required`。标记须为 root 所有的普通文件，标记文件和所在目录均不能由组或其他用户写入，符号链接无效。普通和社区发行包不附带标记，含可同时用于 Deepin 和 UOS 的通用兼容包。专用离线包由打包任务明确指定。已确认国产商业目标在身份不完整时可按管理员标记部署。
- 应用查询共享策略时可发现新启用的离线要求。进程一旦确认强制离线，在该进程生命周期内继续生效。管理员更正身份或撤销标记后重启相关进程才能恢复联网。用户自行选择的「离线模式」可随时关闭，以系统策略为准。

## 能力边界

门禁先于 DNS、套接字、监听、网络凭据、网络客户端及代发联网的子进程。离线限制覆盖公网、内网、TCP/UDP 回环、代理、WebView、浏览器及外部服务代发。离线期间停用在线更新、下载、翻译、跨设备剪贴板、远程备份、在线语音和其他联网功能，界面区分主动离线与系统强制离线。旧配置、导入、环境变量及普通设置不能解除强制离线。

保留本地输入和候选、本地词库、剪贴板、统计、配置、文件操作、备份恢复，以及已有且纯本地的语音和翻译。Unix Domain Socket、D-Bus、Wayland 及 X11 本地 IPC 正常使用。系统强制离线的目标使用本地发行包及离线依赖安装升级。应用不改操作系统网络、防火墙或其他应用配置。

## 验证口径

样本回归证明字段分类。系统调用追踪证明被测入口的网络行为。发行包提取、隔离实例、真实发行版启动与真实桌面操作分别记录。代表平台及独立工作见 [Linux 兼容性验收矩阵](Linux兼容性验收.md)。
