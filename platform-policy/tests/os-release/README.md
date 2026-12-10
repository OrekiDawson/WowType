# 发行版标识测试样本

以下文件仅保留测试所需的发行版字段，省略与判定无关的信息。版本、架构及构建号能从来源确定时列出。未记载表示来源不足以将样本绑定到该值。来源条目用于代码验证，真实运行状态另见验收记录。

| 样本 | 发行版 | 版本 / 架构 / 构建 | 证据 |
| --- | --- | --- | --- |
| `kylin-desktop-v11` | 银河麒麟桌面 | V11 / 未记载 / 未记载 | 用户提供 ID，公开实机输出佐证。[V11 系统信息](https://www.10100.com/article/112700811) |
| `kylin-server-v10-sp3` | 银河麒麟高级服务器 | V10 SP3 / ARM64 / 2401 系列 | 用户提供 ID，开源项目问题附实机输出。[Kubernetes 问题](https://github.com/kubernetes/kubernetes/issues/135975) |
| `uos-desktop-20` | 统信桌面 | V20 Pro / ARM64 / 未记载 | 用户提供 ID，第三方实机输出。[redroid 记录](https://github.com/remote-android/redroid-modules/issues/5) |
| `uos-server-20` | 统信服务器 | V20 / 未记载 / 1050(d) | 用户提供 ID，第三方实机输出。服务器 C 版记录另佐证 `/etc/uos-release`。[服务器 D 版](https://www.modb.pro/db/1802983534524194816)、[服务器 C 版](https://gitee.com/GreatSQL/GreatSQL-Doc/blob/master/docs/build-greatsql-under-openeuler-anolis-uos.md) |
| `nfsdesktop-5.0` | 中科方德桌面 | 5.0 / 未记载 / G220 | 用户提供 ID，第三方实机输出与厂商文档。[实机输出](https://jishuzhan.net/article/1925839842374701058)、[厂商手册](https://www.nfschina.com/data/upload/image/20241129/zm_yhsc.pdf#page=38) |
| `openkylin` | openKylin | 2.0 SP2 / RISC-V / nile | 用户提供 ID，实际启动的开发板记录提供完整标识。此样本不增加 WowType 的 RISC-V 支持范围。[实机输出](https://github.com/ruyisdk/support-matrix/blob/main/LicheePi4A/openKylin/README.md) |
| `deepin-25` | deepin | 25 / AMD64 / 未记载 | 用户提供 ID、继承现有识别。Deepin 25 容器环境已有真实词库按键和软件包证据，样本只用于识别。[插件验收](https://github.com/OrekiDawson/WowType/actions/runs/48475466759/job/148910238132) |
| `newstart` | 中兴新支点 | 用户给出 ID，版本、架构及构建未记载 | 使用用户提供的精确 ID。Linux 产品公开运行记录可查，官方 CGSL V4 / V5 手册独立验证 `/etc/klinux-release`。Linux 版的 ID 仍待官方镜像或 release 包独立提取。[运行记录](https://github.com/vercel-labs/agent-browser/issues/1211)、[厂商手册](https://en.gd-linux.com/docs/CGSL%20V5%20System%20User%20Manual.pdf#page=46) |
| `openeuler-22.03` | openEuler | 22.03 LTS / 未记载 / 未记载 | 用户提供 ID，公开实机输出支持原始混合大小写，社区另给出 `/etc/openEuler-release`。[GreatSQL 记录](https://gitee.com/GreatSQL/GreatSQL-Doc/blob/master/docs/build-greatsql-under-openeuler-anolis-uos.md)、[社区标识文件](https://forum.openeuler.org/t/topic/3015) |
| `anolis-8.6` | Anolis OS | 8.6 / 未记载 / 未记载 | 用户提供 ID，公开实机输出。[GreatSQL 记录](https://gitee.com/GreatSQL/GreatSQL-Doc/blob/master/docs/build-greatsql-under-openeuler-anolis-uos.md) |
| `anolis-8.10` | Anolis OS | 8.10 / AMD64 / 2.an8 | 从官方发行包提取 `/etc/os-release` 和文件清单，确认 `/etc/anolis-release`。样本包 SHA-256 为 `9a00c5f472ddc9edc309dd45a050a692c4c06150cf83cbc0c24c631c615afc24`。[官方 RPM](https://mirrors.openanolis.cn/anolis/8/BaseOS/x86_64/os/Packages/anolis-release-8.10-2.an8.x86_64.rpm) |
| `ctyunos-23.01.2` | 天翼云 CTyunOS | 23.01.2 / 未记载 / 未记载 | 实机输出和独立软件包兼容源码。[SPDK 实机记录](https://www.cnblogs.com/shiwei1930/p/18166597)、[eCapture 系统信息](https://github.com/gojue/ecapture/issues/685) |
| `kylinsec-server` | 麒麟信安服务器 | 3 / 未记载 / Qomolangma | 第三方实机输出及发行版兼容源码。[实机输出](https://greatsql.cn/thread-1085-1-1.html)、[适配源码](https://gitee.com/lijuzhang/opengauss-server/blob/master/opengauss-server.spec?skip_mobile=true) |
| `tencentos-3.1` | TencentOS Server | 3.1 / AMD64 / 未记载 | 厂商迁移手册内的实际输出，独立记录覆盖 4.4。[腾讯云手册](https://main.qcloudimg.com/raw/document/product/pdf/213_12541_en.pdf#page=165)、[4.4 实机记录](https://github.com/nodesource/distributions/issues/1927) |
| `kos-5.8` | 浪潮 KeyarchOS | 5.8 / AMD64 / 10.kos5 | 从发行包提取 `/etc/os-release`，并确认 `/etc/kos-release`。样本包 SHA-256 为 `3f6c93a383c32b3c42291570a9db5e75d3e5ff4b5a0bf727d2897cf0a34601ff`。[发行包镜像](https://mirrors.aliyun.com/keyarchos/5.8/HighAvailability/x86_64/os/Packages/kos-release-5.8-10.kos5.x86_64.rpm)、[厂商升级手册](https://www.ieisystem.com/global/file/2025-01-15/17369065136102c975afc93734c78675019467b21cca044c.pdf#page=5) |
| `opencloudos-8.5` | OpenCloudOS | 8.5 / 未记载 / 未记载 | 厂商文档所示实际输出。[OpenCloudOS 运维文档](https://docs.opencloudos.org/en/OC8/guide/update/) |
| `alinux-4-aie` | Alibaba Cloud Linux | 4.0.2 / 未记载 / ALINUX_UPDATE_ID=2 | 厂商文档所示实际输出。[阿里云文档](https://www.alibabacloud.com/help/en/alinux/agentic-os-getting-started) |
| `bclinux-8.8` | 中国移动 BC-Linux | 8.8 / 未记载 / 未记载 | 实际安装记录。[实机输出](https://www.cnblogs.com/lucifer0622/p/19897800) |
| `euleros-2.0-sp10` | 华为 EulerOS | 2.0 / ARM64 / SP10 | 厂商文档所示实际输出。[华为云 Lite Server 手册](https://support.huaweicloud.com/usermanual-server-modelarts/ModelArts%20Lite%20Server%E7%94%A8%E6%88%B7%E6%8C%87%E5%8D%97-pdf.pdf#page=53) |

## 厂商标识和待取样目标

- 红旗 Linux 的 `/etc/redflag-release` 见 [phpSysInfo 识别源](https://fossies.org/linux/phpsysinfo/data/distros.ini)。桌面 V11 当前缺少可复查的 `ID` 样本。
- 凝思的 `/etc/linx-release` 见 [XenServer 工具](https://github.com/xenserver/xe-guest-utilities/blob/master/mk/xe-linux-distribution#L2166-L2168)；没有据演示文档假定 `os-release` 的 `ID`。
- Ubuntu Kylin 真实安装和镜像记录显示历史版本沿用 Ubuntu 基础 ID，参考 [14.04 专用文件](https://www.shuzhiduo.com/A/n2d9ZnxgzD/)和 [16.04 镜像运行输出](https://developer.cloud.tencent.com/article/1673905?from=15425&frompage=seopage)。现行发行版以实际镜像为准，保留已有精确品牌规则，不因仅安装 UKUI 或上游通用 ID 而命中。
- 银河麒麟工业版、麒麟信安嵌入式 Linux、中兴新支点 Linux 实时版及其他尚无确切系统标识的商业衍生版，需要具体可交付版本的镜像、系统文件或厂商声明。已核实与服务器或桌面共用精确 ID 或专有文件的变体由同一规则覆盖。
- 单引号、字段顺序、无版本号、不同架构和普通发行版反例由测试代码生成。合成输入、用户提供的 ID、厂商文档、发行包静态提取、隔离运行、真实桌面是不同证据层级。此样本库未安装或启动官方 ISO 镜像。
