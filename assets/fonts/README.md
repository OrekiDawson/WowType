# WowType 界面字体

- MiSans、MiSans TC 与 MiSans L3 由构建脚本从[小米官方发行档](https://hyperos.mi.com/font/download)获取并校验。构建缓存可离线复用。原始字体保存在忽略的 private 目录，应用保留专有许可 PDF 和字体内版权。
- Noto Sans CJK 可变 TrueType 集合取自 [Noto Sans CJK Sans2.004](https://github.com/notofonts/noto-cjk/blob/Sans2.004/Sans/Variable/OTC/NotoSansCJK-VF.ttf.ttc)。原始集合包含 SC、TC、HK、JP 和 KR 字体，未经裁剪。许可见 `OFL-NotoSansCJK.txt`。此字体用于缺字回退。
- Material Symbols Rounded 沿用从 Google Fonts 官方字体生成的 v390 WOFF2 图标子集。子集含设置中心所用图标，保持 400 字重、20 光学尺寸及填充轴。许可见 `LICENSE-MaterialSymbols.txt`。[官方图标指南](https://developers.google.com/fonts/docs/material_symbols)。

- JetBrains Mono v2.304 用于代码及终端，许可见 `OFL-JetBrainsMono.txt`。[官方发布](https://github.com/JetBrains/JetBrainsMono/releases/tag/v2.304)。

`SHA256SUMS` 记录开源资源及授权文本。资源随应用分发，应用不需要在运行时下载。Linux GTK 通过进程内 Fontconfig 注册 MiSans、MiSans TC、MiSans L3 与 Noto Sans CJK，不改变系统字体配置。
