//! Shared platform capability policy used before WowType initializes network
//! clients, listeners, credential access, or network-capable child processes.

mod distribution;

use std::fmt;

pub use distribution::{classify_os_release, DistributionClass};

pub const OFFLINE_MODE_MESSAGE: &str = "当前系统强制离线，联网功能不可用";

/// Whether WowType may use network features on the current host.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NetworkPolicy {
    Allowed,
    OfflineRequired,
    UserOffline,
}

impl NetworkPolicy {
    pub fn current() -> Self {
        #[cfg(target_os = "linux")]
        {
            let system = distribution::system_policy();
            if system.allows_network() && user_offline_file().is_some_and(|path| path.is_file()) {
                Self::UserOffline
            } else {
                system
            }
        }
        #[cfg(not(target_os = "linux"))]
        {
            Self::Allowed
        }
    }

    pub const fn allows_network(self) -> bool {
        matches!(self, Self::Allowed)
    }

    pub const fn offline_reason(self) -> Option<&'static str> {
        match self {
            Self::Allowed => None,
            Self::OfflineRequired => Some(OFFLINE_MODE_MESSAGE),
            Self::UserOffline => Some("已开启离线模式，联网功能不可用"),
        }
    }

    pub fn ensure_network(self) -> Result<(), OfflineMode> {
        self.offline_reason()
            .map_or(Ok(()), |reason| Err(OfflineMode(reason)))
    }
}

#[cfg(target_os = "linux")]
fn user_offline_file() -> Option<std::path::PathBuf> {
    use std::{env, path::PathBuf};

    env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| {
            env::var_os("HOME")
                .map(PathBuf::from)
                .filter(|path| path.is_absolute())
                .map(|path| path.join(".config"))
        })
        .map(|path| path.join("wowtype/offline-mode"))
}

/// Updates the local opt-in without weakening administrator or system policy.
#[cfg(target_os = "linux")]
pub fn set_user_offline(enabled: bool) -> std::io::Result<()> {
    use std::{fs, io};

    distribution::system_policy()
        .ensure_network()
        .map_err(|err| io::Error::new(io::ErrorKind::PermissionDenied, err))?;
    let path = user_offline_file()
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "无法找到用户配置目录"))?;
    if enabled {
        let dir = path.parent().expect("offline-mode has a parent directory");
        fs::create_dir_all(dir)?;
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(_) => Ok(()),
            Err(err) if err.kind() == io::ErrorKind::AlreadyExists && path.is_file() => Ok(()),
            Err(err) => Err(err),
        }
    } else {
        match fs::remove_file(path) {
            Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
            result => result,
        }
    }
}

/// Convenience gate for production call sites.
pub fn ensure_network_allowed() -> Result<(), OfflineMode> {
    NetworkPolicy::current().ensure_network()
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OfflineMode(&'static str);

impl fmt::Display for OfflineMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

impl std::error::Error for OfflineMode {}
