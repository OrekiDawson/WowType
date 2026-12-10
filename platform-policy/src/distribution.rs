#[cfg(target_os = "linux")]
use crate::NetworkPolicy;
#[cfg(any(target_os = "linux", test))]
use std::io;

/// Identity is independent of administrator and user network policy.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DistributionClass {
    CommercialXinchuang,
    OpenSourceCommunity,
    Other,
    Unknown,
}

const COMMERCIAL_IDS: &[&str] = &[
    "alinux",
    "bclinux",
    "ctyunos",
    "euleros",
    "kos",
    "kylin",
    "kylin-desktop",
    "kylinsecos",
    "newstartos",
    "nfsdesktop",
    "tencentos",
    "uniontech",
    "uniontechos",
    "uos",
];

const COMMUNITY_IDS: &[&str] = &[
    "anolis",
    "deepin",
    "opencloudos",
    "openeuler",
    "openkylin",
    "ubuntu-kylin",
    "ubuntukylin",
];

const OTHER_IDS: &[&str] = &[
    "almalinux",
    "arch",
    "centos",
    "debian",
    "fedora",
    "nixos",
    "opensuse",
    "opensuse-leap",
    "opensuse-tumbleweed",
    "rhel",
    "rocky",
    "ubuntu",
];

#[cfg(any(target_os = "linux", test))]
const COMMERCIAL_RELEASE_FILES: &[&str] = &[
    "/etc/klinux-release",
    "/etc/kos-release",
    "/etc/kylin-release",
    "/etc/kylinsec-release",
    "/etc/linx-release",
    "/etc/redflag-release",
    "/etc/uniontechos-release",
    "/etc/uos-release",
];

#[cfg(any(target_os = "linux", test))]
const COMMUNITY_RELEASE_FILES: &[&str] = &[
    "/etc/anolis-release",
    "/etc/deepin-version",
    "/etc/openEuler-release",
    "/etc/ubuntukylin-release",
];

#[cfg(any(target_os = "linux", test))]
const OFFLINE_MARKERS: &[&str] = &[
    "/etc/wowtype/offline-required",
    "/usr/share/wowtype/offline-required",
];

#[cfg(target_os = "linux")]
pub(crate) fn system_policy() -> NetworkPolicy {
    use std::sync::atomic::AtomicBool;
    static FORCED_OFFLINE: AtomicBool = AtomicBool::new(false);

    linux_system_policy(&FORCED_OFFLINE, || {
        system_requires_offline(read_system_release, trusted_file)
    })
}

#[cfg(target_os = "linux")]
fn linux_system_policy(
    forced: &std::sync::atomic::AtomicBool,
    detect: impl FnOnce() -> bool,
) -> NetworkPolicy {
    use std::sync::atomic::Ordering::SeqCst;

    if !forced.load(SeqCst) && detect() {
        forced.store(true, SeqCst);
    }
    if forced.load(SeqCst) {
        NetworkPolicy::OfflineRequired
    } else {
        NetworkPolicy::Allowed
    }
}

#[cfg(target_os = "linux")]
fn read_system_release(path: &str) -> io::Result<String> {
    use std::fs;

    match fs::read_to_string(path) {
        Err(err) if err.kind() == io::ErrorKind::NotFound => {
            // A dangling release-file symlink is a broken primary file.
            match fs::symlink_metadata(path) {
                Ok(_) => Err(io::ErrorKind::InvalidData.into()),
                Err(metadata_err) => Err(metadata_err),
            }
        }
        result => result,
    }
}

#[cfg(target_os = "linux")]
fn trusted_file(path: &str) -> bool {
    use std::{fs, os::unix::fs::MetadataExt};

    let controlled = |entry: &fs::Metadata| entry.uid() == 0 && entry.mode() & 0o022 == 0;
    if OFFLINE_MARKERS.contains(&path) {
        let Some(parent) = std::path::Path::new(path).parent() else {
            return false;
        };
        if !fs::symlink_metadata(parent).is_ok_and(|dir| dir.is_dir() && controlled(&dir)) {
            return false;
        }
        return fs::symlink_metadata(path).is_ok_and(|file| file.is_file() && controlled(&file));
    }
    // Vendor packages can use symlinks to their own regular release files.
    fs::metadata(path).is_ok_and(|file| file.is_file() && controlled(&file))
}

#[cfg(any(target_os = "linux", test))]
fn system_requires_offline(
    read: impl FnMut(&str) -> io::Result<String>,
    trusted_file: impl Fn(&str) -> bool,
) -> bool {
    OFFLINE_MARKERS.iter().any(|path| trusted_file(path))
        || classify_linux(read, trusted_file) == DistributionClass::CommercialXinchuang
}

#[cfg(any(target_os = "linux", test))]
fn classify_linux(
    mut read: impl FnMut(&str) -> io::Result<String>,
    trusted_file: impl Fn(&str) -> bool,
) -> DistributionClass {
    let release = match read("/etc/os-release") {
        Err(err) if err.kind() == io::ErrorKind::NotFound => read("/usr/lib/os-release"),
        result => result,
    };
    let class = release
        .as_deref()
        .map(classify_os_release)
        .unwrap_or(DistributionClass::Unknown);
    if class == DistributionClass::CommercialXinchuang
        || COMMERCIAL_RELEASE_FILES
            .iter()
            .any(|path| trusted_file(path))
        || (trusted_file("/etc/.kyinfo")
            && read("/etc/.kyinfo").is_ok_and(|contents| is_kylin_commercial_edition(&contents)))
        || (trusted_file("/etc/os-version")
            && read("/etc/os-version").is_ok_and(|contents| is_uos_commercial_edition(&contents)))
    {
        return DistributionClass::CommercialXinchuang;
    }
    if COMMUNITY_RELEASE_FILES
        .iter()
        .any(|path| trusted_file(path))
        || (trusted_file("/etc/lsb-release")
            && read("/etc/lsb-release").is_ok_and(|contents| {
                normalized_id(&contents, "DISTRIB_ID").is_some_and(|id| is_ubuntu_kylin_id(&id))
                    || value(&contents, "DISTRIB_DESCRIPTION").is_some_and(is_ubuntu_kylin_name)
            }))
    {
        return DistributionClass::OpenSourceCommunity;
    }
    class
}

/// Retains sample classification without looking at network or user settings.
pub fn classify_os_release(contents: &str) -> DistributionClass {
    let Some(id) = normalized_id(contents, "ID") else {
        return DistributionClass::Unknown;
    };
    let id = id.as_str();
    if COMMERCIAL_IDS.contains(&id) {
        DistributionClass::CommercialXinchuang
    } else if COMMUNITY_IDS.contains(&id)
        || (id == "ubuntu"
            && ["NAME", "PRETTY_NAME", "FULL_NAME"]
                .into_iter()
                .filter_map(|key| value(contents, key))
                .any(is_ubuntu_kylin_name))
    {
        DistributionClass::OpenSourceCommunity
    } else if OTHER_IDS.contains(&id) {
        DistributionClass::Other
    } else {
        DistributionClass::Unknown
    }
}

#[cfg(any(target_os = "linux", test))]
fn is_kylin_commercial_edition(contents: &str) -> bool {
    let Some((_, fields)) = contents.split_once("[dist]") else {
        return false;
    };
    let distribution = fields.split("\n[").next().unwrap_or_default();
    matches!(
        normalized_id(distribution, "name").as_deref(),
        Some("kylin" | "kylin-desktop" | "kylin-server" | "kylin-desktop-edu")
    ) && value(distribution, "dist_id").is_some_and(|id| {
        let id = id.to_ascii_lowercase();
        id.starts_with("kylin-desktop-") || id.starts_with("kylin-server-")
    })
}

#[cfg(any(target_os = "linux", test))]
fn is_uos_commercial_edition(contents: &str) -> bool {
    let product = value(contents, "ProductType");
    let name = value(contents, "SystemName");
    let edition = normalized_id(contents, "EditionName");
    matches!(
        (name, product, edition.as_deref()),
        (
            Some("UnionTech OS Desktop"),
            Some("Desktop"),
            Some("e" | "professional")
        ) | (
            Some("UnionTech OS Server"),
            Some("Server"),
            Some("a" | "c" | "d")
        )
    )
}

#[cfg(any(target_os = "linux", test))]
fn is_ubuntu_kylin_id(id: &str) -> bool {
    matches!(id, "ubuntu-kylin" | "ubuntukylin")
}

fn is_ubuntu_kylin_name(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    name == "ubuntu kylin" || name.starts_with("ubuntu kylin ")
}

fn normalized_id(contents: &str, key: &str) -> Option<String> {
    value(contents, key)
        .filter(|id| {
            !id.is_empty()
                && id
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
        })
        .map(str::to_ascii_lowercase)
}

fn value<'a>(contents: &'a str, wanted: &str) -> Option<&'a str> {
    // os-release(5) says to use the last value if a key is repeated.
    contents.lines().rev().find_map(|line| {
        let line = line.trim();
        if line.starts_with('#') {
            return None;
        }
        let (key, raw) = line.split_once('=')?;
        (key.trim_end() == wanted).then(|| unquote(raw.trim()).trim())
    })
}

fn unquote(raw: &str) -> &str {
    if raw.len() >= 2 {
        let first = raw.as_bytes()[0];
        let last = raw.as_bytes()[raw.len() - 1];
        if (first == b'"' && last == b'"') || (first == b'\'' && last == b'\'') {
            return &raw[1..raw.len() - 1];
        }
    }
    raw
}

#[cfg(test)]
#[path = "identity_tests.rs"]
mod tests;
