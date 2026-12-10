use super::*;
use 发行版类别::{其他, 商业信创, 开源社区, 未知};

#[test]
fn classifies_recorded_target_samples() {
    let samples = [
        (include_str!("../tests/os-release/alinux-4-aie"), 商业信创),
        (include_str!("../tests/os-release/anolis-8.6"), 开源社区),
        (include_str!("../tests/os-release/anolis-8.10"), 开源社区),
        (include_str!("../tests/os-release/bclinux-8.8"), 商业信创),
        (
            include_str!("../tests/os-release/ctyunos-23.01.2"),
            商业信创,
        ),
        (include_str!("../tests/os-release/deepin-25"), 开源社区),
        (
            include_str!("../tests/os-release/euleros-2.0-sp10"),
            商业信创,
        ),
        (include_str!("../tests/os-release/kos-5.8"), 商业信创),
        (
            include_str!("../tests/os-release/kylin-desktop-v11"),
            商业信创,
        ),
        (
            include_str!("../tests/os-release/kylin-server-v10-sp3"),
            商业信创,
        ),
        (
            include_str!("../tests/os-release/kylinsec-server"),
            商业信创,
        ),
        (include_str!("../tests/os-release/newstart"), 商业信创),
        (include_str!("../tests/os-release/nfsdesktop-5.0"), 商业信创),
        (
            include_str!("../tests/os-release/opencloudos-8.5"),
            开源社区,
        ),
        (
            include_str!("../tests/os-release/openeuler-22.03"),
            开源社区,
        ),
        (include_str!("../tests/os-release/openkylin"), 开源社区),
        (include_str!("../tests/os-release/tencentos-3.1"), 商业信创),
        (include_str!("../tests/os-release/uos-desktop-20"), 商业信创),
        (include_str!("../tests/os-release/uos-server-20"), 商业信创),
    ];
    for (contents, class) in samples {
        assert_eq!(classify_os_release(contents), class, "{contents}");
        assert_eq!(
            system_requires_offline(|_| Ok(contents.into()), |_| false),
            class == 商业信创,
            "{contents}"
        );
    }
}

#[test]
fn normalizes_exact_ids_and_ignores_optional_fields() {
    for (contents, class) in [
        (
            "VERSION_ID=V9\n ID = '  KyLiN  ' \nBUILD_ID=old-sp2",
            商业信创,
        ),
        (
            "ID=\" openEuler \"\nARCH=aarch64\nVERSION_ID=24.03",
            开源社区,
        ),
        (
            "ID=UOS\nARCH=x86_64\nVERSION_ID=\nBUILD_ID=\nPRETTY_NAME=\"Unrelated\"",
            商业信创,
        ),
        ("ID=anolis", 开源社区),
        ("# ID=ubuntu\nID=deepin\nPRETTY_NAME=\"$HOME\"\n", 开源社区),
        ("ID=ubuntu\nID=deepin\n", 开源社区),
        ("ID=kylin\nID=ubuntu", 其他),
        ("# ID=UOS\nID=ubuntu # ordinary Linux", 未知),
        ("ID=\"uos'\n", 未知),
        ("ID=$(printf deepin)\n", 未知),
        ("ID=ubuntu-kylin", 开源社区),
        ("ID=ubuntukylin", 开源社区),
        ("ID=kylin-desktop", 商业信创),
        ("ID=uniontech", 商业信创),
        ("ID=uniontechos", 商业信创),
    ] {
        assert_eq!(classify_os_release(contents), class, "{contents}");
    }
}

#[test]
fn does_not_infer_from_ancestry_architecture_or_locale() {
    for id in ["debian", "ubuntu", "fedora", "rhel", "arch", "rocky"] {
        let contents = format!(
            "ID={id}\nID_LIKE=\"kylin openeuler debian rhel fedora centos\"\nARCH=loongarch64\nLANG=zh_CN.UTF-8"
        );
        assert_eq!(classify_os_release(&contents), 其他, "{id}");
    }
    for id in ["sylixos", "rt-thread", "harmonyos", "unverified-derivative"] {
        assert_eq!(
            classify_os_release(&format!("ID={id}\nID_LIKE=kylin")),
            未知
        );
    }
    assert_eq!(
        classify_os_release("PRETTY_NAME=\"Ubuntu Kylin 24.04\""),
        未知
    );
    assert_eq!(
        classify_os_release("ID=debian\nPRETTY_NAME=\"Ubuntu Kylin 24.04\""),
        其他
    );
    assert_eq!(
        classify_os_release("ID=ubuntu\nNAME=\"Ubuntu Kylin\""),
        开源社区
    );
}

#[test]
fn primary_file_wins_and_only_absence_enables_fallback() {
    use io::ErrorKind::{InvalidData, NotFound, PermissionDenied};

    assert_eq!(
        classify_linux(
            |path| match path {
                "/etc/os-release" => Err(NotFound.into()),
                "/usr/lib/os-release" => Ok("ID=kylin".into()),
                _ => panic!("unexpected read: {path}"),
            },
            |_| false,
        ),
        商业信创
    );
    for (primary, expected) in [
        (Ok("ID=ubuntu"), 其他),
        (Ok("ID=deepin"), 开源社区),
        (Ok("ID=broken identity"), 未知),
        (Err(PermissionDenied), 未知),
        (Err(InvalidData), 未知),
    ] {
        assert_eq!(
            classify_linux(
                |path| {
                    assert_eq!(path, "/etc/os-release");
                    primary.map(str::to_owned).map_err(io::Error::from)
                },
                |_| false,
            ),
            expected,
        );
    }
}

#[test]
fn classifies_conflicting_vendor_markers_and_shared_ids() {
    for path in COMMERCIAL_RELEASE_FILES {
        assert!(
            system_requires_offline(
                |source| {
                    assert_eq!(source, "/etc/os-release");
                    Ok("ID=anolis".into())
                },
                |candidate| candidate == *path,
            ),
            "{path}"
        );
    }
    for path in COMMUNITY_RELEASE_FILES {
        assert_eq!(
            classify_linux(
                |_| Err(io::ErrorKind::NotFound.into()),
                |candidate| candidate == *path,
            ),
            开源社区,
            "{path}"
        );
    }
    for (file, edition, class) in [
        ("/etc/os-version", "[Version]\nSystemName=UnionTech OS Server\nProductType=Server\nEditionName=d\nMajorVersion=20", 商业信创),
        ("/etc/os-version", "[Version]\nSystemName=Deepin\nProductType=Desktop\nEditionName=Community\nMajorVersion=23", 开源社区),
        ("/etc/os-version", "[Version]\nSystemName=Unverified\nProductType=Server\nEditionName=Enterprise", 开源社区),
        ("/etc/.kyinfo", "[dist]\nname=Kylin\nmilestone=V10\ndist_id=Kylin-Server-V10-SP3-General-Release-2303", 商业信创),
        ("/etc/.kyinfo", "[dist]\nname=openKylin\nmilestone=2.0", 开源社区),
    ] {
        assert_eq!(classify_linux(
            |path| if path == file { Ok(edition.into()) } else { Ok("ID=openkylin".into()) },
            |path| path == file,
        ), class);
    }
    assert_eq!(
        classify_linux(
            |path| match path {
                "/etc/os-release" => Err(io::ErrorKind::PermissionDenied.into()),
                "/etc/lsb-release" =>
                    Ok("DISTRIB_ID=Ubuntu\nDISTRIB_DESCRIPTION=\"Ubuntu Kylin 16.04\"".into()),
                _ => panic!("unexpected read: {path}"),
            },
            |path| path == "/etc/lsb-release",
        ),
        开源社区
    );
}

#[test]
fn administrator_and_package_markers_apply_to_every_class() {
    for marker in OFFLINE_MARKERS {
        assert!(system_requires_offline(
            |_| panic!("a trusted marker is sufficient"),
            |path| path == *marker,
        ));
        assert_eq!(
            classify_linux(|_| Ok("ID=deepin".into()), |path| path == *marker,),
            开源社区
        );
    }
}

#[cfg(target_os = "linux")]
#[test]
fn active_process_stays_forced_offline_after_identity_changes() {
    use std::sync::atomic::AtomicBool;

    let offline = AtomicBool::new(false);
    assert_eq!(
        linux_system_policy(&offline, || false),
        NetworkPolicy::Allowed
    );
    assert_eq!(
        linux_system_policy(&offline, || true),
        NetworkPolicy::OfflineRequired
    );
    assert_eq!(
        linux_system_policy(&offline, || panic!("must stay offline")),
        NetworkPolicy::OfflineRequired,
    );
}
