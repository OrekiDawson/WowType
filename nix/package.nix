# WowType：fcitx5 插件 + 设置界面 + 自检工具 + 词库。
# 用法见 flake.nix 和 docs/INSTALL.md 的「NixOS / Nix」一节。
{
  lib,
  stdenv,
  fetchurl,
  rustPlatform,
  cargo,
  rustc,
  cmake,
  kdePackages,
  pkg-config,
  gobject-introspection,
  wrapGAppsHook4,
  fcitx5,
  alsa-lib,
  gtk4,
  libadwaita,
  python3,
}:

let
  # 和 core/Cargo.toml 保持一致
  version = (lib.importTOML ../core/Cargo.toml).package.version;

  # 词库不在 git 里：用发布页上的词库压缩包（scripts/package-deb.sh data 打的），按哈希固定。
  # 换了词库的版本发版后，发布流程会自动开 PR 改这三行（.github/scripts/nix-data-pr.sh）；
  # 手动改的话 hash 在发布页 SHA256SUMS 里，nix hash convert --hash-algo sha256 <十六进制> 转成 SRI 格式。
  dataVersion = "2026.11.11.8";
  data = fetchurl {
    url = "https://github.com/Gloridust/WowType/releases/download/v0.6.0/wowtype-data-rime-ice-${dataVersion}.tar.gz";
    hash = "sha256-uF18Z955bV8tjfrNdc6m4tbVPDNSqi6ZC5qqSnEFVkA=";
  };

  pythonEnv = python3.withPackages (ps: [ ps.pygobject3 ]);
in
stdenv.mkDerivation {
  pname = "wowtype";
  inherit version;

  src = lib.fileset.toSource {
    root = ../.;
    fileset = lib.fileset.unions [
      ../Cargo.toml
      ../Cargo.lock
      ../core
      ../voice
      ../voice-daemon
      ../sync
      ../platform-policy
      ../settings-ui/src-tauri
      ../fcitx5-addon
      ../icons
      ../assets/fonts
      ../scripts/prepare-gui-fonts.py
      ../themes
      ../settings
      ../README.md
    ];
  };

  cargoDeps = rustPlatform.importCargoLock { lockFile = ../Cargo.lock; };

  postPatch = let
    official = file: sha256: fetchurl {
      url = "https://hyperos.mi.com/font-download/" + file;
      inherit sha256;
    };
    miSans = official "MiSans.zip" "b6aa1fc827035922612df8edf36e5609bca1c5441e25cd57572204569b7b81d9";
    miSansTC = official "MiSans_TC.zip" "417831f033601f1738fefb2ce9158586d0143385a9dd0c4cfa985bcc16c7443b";
    miSansL3 = official "MiSans_L3.zip" "467fe0171ec9ea21d925aba9c032b1a775a3e756c458f075e7a2ee57568b0c79";
    license = official
      "MiSans%E5%AD%97%E4%BD%93%E7%9F%A5%E8%AF%86%E4%BA%A7%E6%9D%83%E8%AE%B8%E5%8F%AF%E5%8D%8F%E8%AE%AE.pdf"
      "4a93a27cd2bd81b3b5ecfd0a853144a876fa26938a93a68443c67d74172fcb86";
  in ''
    mkdir -p "$TMPDIR/wowtype-font-cache"
    ln -s ${miSans} "$TMPDIR/wowtype-font-cache/MiSans.zip"
    ln -s ${miSansTC} "$TMPDIR/wowtype-font-cache/MiSans_TC.zip"
    ln -s ${miSansL3} "$TMPDIR/wowtype-font-cache/MiSans_L3.zip"
    ln -s ${license} "$TMPDIR/wowtype-font-cache/MiSans-LICENSE.pdf"
    ${python3}/bin/python3 scripts/prepare-gui-fonts.py --offline --cache-dir "$TMPDIR/wowtype-font-cache"
    substituteInPlace core/src/bin/check.rs \
      --replace-fail /usr/share/wowtype "$out/share/wowtype"
  '';

  nativeBuildInputs = [
    rustPlatform.cargoSetupHook
    cargo
    rustc
    cmake
    kdePackages.extra-cmake-modules
    pkg-config
    gobject-introspection
    wrapGAppsHook4
  ];

  buildInputs = [
    fcitx5
    alsa-lib
    gtk4
    libadwaita
    pythonEnv
  ];

  # 插件静态链接 Rust 核心：CMake 配置时 target/release/libwowtype_core.a 必须已经在
  preConfigure = ''
    cargo build --release --frozen --offline -p wowtype-core
  '';

  cmakeDir = "../fcitx5-addon";
  cmakeFlags = [
    (lib.cmakeFeature "WOWTYPE_VERSION" version)
    # fcitx5 的 CMake 配置里这个目录指向 fcitx5 自己的 store 路径，要装进本包
    (lib.cmakeFeature "FCITX_INSTALL_PKGDATADIR" "${placeholder "out"}/share/fcitx5")
  ];

  postInstall = ''
    rm -rf "$out/include"
    for bin in wowtype-check wowtype-show wowtype-sync; do
      install -Dm755 "../target/release/$bin" "$out/bin/$bin"
    done

    mkdir -p data
    tar -xzf ${data} -C data
    install -Dm644 -t "$out/share/wowtype" data/lexicon.tsv data/english.txt data/words.lm
    # 数据清单（docs/DATA.md「数据版本标记」）：REV=6 起的词库包里才有，钉的还是旧包时没有
    if [ -f data/DATA-MANIFEST ]; then
      install -Dm644 -t "$out/share/wowtype" data/DATA-MANIFEST
    fi
    # 整句增强模型 nnlm.bin（WowType 自己训的，CC BY-SA 4.0）：词库包是 package-deb.sh data 打的，
    # make-data.sh 下载到了模型的那次发版起包里才有它；钉的还是更早的包时没有，插件只是不做整句增强
    # （用户可以自己导入微信输入法的模型）。发版后 nix-data-pr.sh 换成新包，就自动带上
    if [ -f data/nnlm.bin ]; then
      install -Dm644 -t "$out/share/wowtype" data/nnlm.bin
    fi
    install -Dm644 ../README.md "$out/share/doc/wowtype/README.md"
    install -Dm644 data/SOURCE.txt "$out/share/doc/wowtype/DATA-SOURCE.txt"
    echo ${dataVersion} > "$out/share/doc/wowtype/DATA-VERSION"
    install -Dm644 data/LICENSE "$out/share/licenses/wowtype/LICENSE.rime-ice"
    # 五笔码表（rime-wubi，LGPL-3.0）：make-data.sh 的 REV=5 起，词库包里才有它。上面钉的还是旧包时没有它，
    # 设置里五笔灰掉；发版后 nix-data-pr.sh 换成新包，这个判断就总是成立
    if [ -f data/wubi86.tsv ]; then
      install -Dm644 -t "$out/share/wowtype" data/wubi86.tsv
      install -Dm644 -t "$out/share/doc/wowtype" data/WUBI-SOURCE.txt data/WUBI-AUTHORS
      install -Dm644 data/WUBI-LICENSE "$out/share/licenses/wowtype/LICENSE.rime-wubi"
    fi

    # 设置界面：用带 PyGObject 的 Python，词库路径指到本包
    substituteInPlace "$out/bin/wowtype-config" \
      --replace-fail '#!/usr/bin/python3' '#!${pythonEnv.interpreter}' \
      --replace-fail /usr/share/wowtype "$out/share/wowtype" \
      --replace-fail /usr/share/doc/wowtype "$out/share/doc/wowtype"
  '';

  # 只给设置界面套 GTK 环境（GI_TYPELIB_PATH 等），别的 ELF 不用
  dontWrapGApps = true;
  postFixup = ''
    wrapGApp "$out/bin/wowtype-config"
    # The shared settings UI can identify this binary wrapper without executing legacy launchers.
    printf 'wowtype-config:1\n' > "$out/bin/.wowtype-config-update-bridge"
  '';

  doInstallCheck = stdenv.buildPlatform.canExecute stdenv.hostPlatform;
  installCheckPhase = ''
    runHook preInstallCheck
    test -f "$out/bin/.wowtype-config-update-bridge"
    test "$("$out/bin/wowtype-config" --settings-update-info version)" = "${version}"
    runHook postInstallCheck
  '';

  passthru = {
    inherit data dataVersion;
  };

  meta = {
    description = "WeChat-style pinyin input method for fcitx5, with bundled dictionaries and language model";
    homepage = "https://github.com/Gloridust/WowType";
    license = with lib.licenses; [
      mit
      asl20
      unicode-30
      gpl3Only # 词库（rime-ice）
      cc-by-sa-40 # 词级语言模型 words.lm、整句增强模型 nnlm.bin
      lgpl3Only # 五笔码表 wubi86.tsv（rime-wubi）
    ];
    platforms = lib.platforms.linux;
    mainProgram = "wowtype-config";
  };
}
