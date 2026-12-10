use super::*;
use DistributionClass::{CommercialXinchuang, OpenSourceCommunity, Other, Unknown};

#[test]
fn classifies_recorded_target_samples() {
    let samples = [
        (
            include_str!("../tests/os-release/alinux-4-aie"),
            CommercialXinchuang,
        ),
        (
            include_str!("../tests/os-release/anolis-8.6"),
            OpenSourceCommunity,
        ),
        (
            include_str!("../tests/os-release/anolis-8.10"),
            OpenSourceCommunity,
        ),
        (
            include_str!("../tests/os-release/bclinux-8.8"),
            CommercialXinchuang,
        ),
        (
            include_str!("../tests/os-release/ctyunos-23.01.2"),
            CommercialXinchuang,
        ),
        (
            include_str!("../tests/os-release/deepin-25"),
            OpenSourceCommunity,
        ),
        (
            include_str!("../tests/os-release/euleros-2.0-sp10"),
            CommercialXinchuang,
        ),
        (
            include_str!("../tests/os-release/kos-5.8"),
            CommercialXinchuang,
        ),
        (
            include_str!("../tests/os-release/kylin-desktop-v11"),
            CommercialXinchuang,
        ),
        (
            include_str!("../tests/os-release/kylin-server-v10-sp3"),
            CommercialXinchuang,
        ),
        (
            include_str!("../tests/os-release/kylinsec-server"),
            CommercialXinchuang,
        ),
        (
            include_str!("../tests/os-release/newstart"),
            CommercialXinchuang,
        ),
        (
            include_str!("../tests/os-release/nfsdesktop-5.0"),
            CommercialXinchuang,
        ),
        (
            include_str!("../tests/os-release/opencloudos-8.5"),
            OpenSourceCommunity,
        ),
        (
            include_str!("../tests/os-release/openeuler-22.03"),
            OpenSourceCommunity,
        ),
        (
            include_str!("../tests/os-release/openkylin"),
            OpenSourceCommunity,
        ),
        (
            include_str!("../tests/os-release/tencentos-3.1"),
            CommercialXinchuang,
        ),
        (
            include_str!("../tests/os-release/uos-desktop-20"),
            CommercialXinchuang,
        ),
        (
            include_str!("../tests/os-release/uos-server-20"),
            CommercialXinchuang,
        ),
    ];
    for (contents, class) in samples {
        assert_eq!(classify_os_release(contents), class, "{contents}");
        assert_eq!(
            system_requires_offline(|_| Ok(contents.into()), |_| false),
            class == CommercialXinchuang,
            "{contents}"
        );
    }
}

#[test]
fn normalizes_exact_ids_and_ignores_optional_fields() {
    for (contents, class) in [
        (
            "VERSION_ID=V9\n ID = '  KyLiN  ' \nBUILD_ID=old-sp2",
            CommercialXinchuang,
        ),
        (
            "ID=\" openEuler \"\nARCH=aarch64\nVERSION_ID=24.03",
            OpenSourceCommunity,
        ),
        (
            "ID=UOS\nARCH=x86_64\nVERSION_ID=\nBUILD_ID=\nPRETTY_NAME=\"Unrelated\"",
            CommercialXinchuang,
        ),
        ("ID=anolis", OpenSourceCommunity),
        (
            "# ID=ubuntu\nID=deepin\nPRETTY_NAME=\"$HOME\"\n",
            OpenSourceCommunity,
        ),
        ("ID=ubuntu\nID=deepin\n", OpenSourceCommunity),
        ("ID=kylin\nID=ubuntu", Other),
        ("# ID=UOS\nID=ubuntu # ordinary Linux", Unknown),
        ("ID=\"uos'\n", Unknown),
        ("ID=$(printf deepin)\n", Unknown),
        ("ID=ubuntu-kylin", OpenSourceCommunity),
        ("ID=ubuntukylin", OpenSourceCommunity),
        ("ID=kylin-desktop", CommercialXinchuang),
        ("ID=uniontech", CommercialXinchuang),
        ("ID=uniontechos", CommercialXinchuang),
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
        assert_eq!(classify_os_release(&contents), Other, "{id}");
    }
    for id in ["sylixos", "rt-thread", "harmonyos", "unverified-derivative"] {
        assert_eq!(
            classify_os_release(&format!("ID={id}\nID_LIKE=kylin")),
            Unknown
        );
    }
    assert_eq!(
        classify_os_release("PRETTY_NAME=\"Ubuntu Kylin 24.04\""),
        Unknown
    );
    assert_eq!(
        classify_os_release("ID=debian\nPRETTY_NAME=\"Ubuntu Kylin 24.04\""),
        Other
    );
    assert_eq!(
        classify_os_release("ID=ubuntu\nNAME=\"Ubuntu Kylin\""),
        OpenSourceCommunity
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
        CommercialXinchuang
    );
    for (primary, expected) in [
        (Ok("ID=ubuntu"), Other),
        (Ok("ID=deepin"), OpenSourceCommunity),
        (Ok("ID=broken identity"), Unknown),
        (Err(PermissionDenied), Unknown),
        (Err(InvalidData), Unknown),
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
            OpenSourceCommunity,
            "{path}"
        );
    }
    for (file, edition, class) in [
        ("/etc/os-version", "[Version]\nSystemName=UnionTech OS Server\nProductType=Server\nEditionName=d\nMajorVersion=20", CommercialXinchuang),
        ("/etc/os-version", "[Version]\nSystemName=Deepin\nProductType=Desktop\nEditionName=Community\nMajorVersion=23", OpenSourceCommunity),
        ("/etc/os-version", "[Version]\nSystemName=Unverified\nProductType=Server\nEditionName=Enterprise", OpenSourceCommunity),
        ("/etc/.kyinfo", "[dist]\nname=Kylin\nmilestone=V10\ndist_id=Kylin-Server-V10-SP3-General-Release-2303", CommercialXinchuang),
        ("/etc/.kyinfo", "[dist]\nname=openKylin\nmilestone=2.0", OpenSourceCommunity),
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
        OpenSourceCommunity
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
            OpenSourceCommunity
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
