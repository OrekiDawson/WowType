use std::{collections::BTreeMap, fs};
use wowtype_config_sync::{BackupRepository, LocalWord, SyncDocument, VersionedSetting, WordRecord};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = std::env::temp_dir().join(format!("wowtype-sync-smoke-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let remote_path = root.join("remote.git");
    let _bare = git2::Repository::init_bare(&remote_path)?;

    let device_a = BackupRepository::open(root.join("device-a"))?;
    assert!(device_a
        .add_remote("bad-https", "https://user:secret@example.invalid/repo.git", true)
        .is_err());
    assert!(device_a
        .add_remote("bad-ssh", "ssh://user:secret@example.invalid/repo.git", true)
        .is_err());
    assert!(device_a
        .add_remote("public", "https://example.invalid/repo.git", false)
        .is_err());
    let mut a = SyncDocument::empty();
    a.settings.insert(
        "PageSize".into(),
        VersionedSetting {
            value: serde_json::json!("7"),
            changed_at_ms: 1,
            device_id: device_a.device_id().into(),
        },
    );
    let word = WordRecord {
        code: "nihao".into(),
        word: "你好".into(),
        frequency: 1,
        deleted: false,
        changed_at_ms: 1,
        device_id: device_a.device_id().into(),
    };
    a.words.insert(WordRecord::stable_id(&word.code, &word.word), word);
    device_a.snapshot(a, "Device A backup")?;
    device_a.add_remote("backup", remote_path.to_str().unwrap(), true)?;
    device_a.synchronize("backup", true)?;

    let device_b = BackupRepository::open(root.join("device-b"))?;
    let mut b = SyncDocument::empty();
    b.settings.insert(
        "InputScheme".into(),
        VersionedSetting {
            value: serde_json::json!("Shuangpin"),
            changed_at_ms: 2,
            device_id: device_b.device_id().into(),
        },
    );
    device_b.snapshot(b, "Device B backup")?;
    device_b.add_remote("backup", remote_path.to_str().unwrap(), true)?;
    device_b.synchronize("backup", true)?;

    let merged = device_b.latest()?.expect("sync should produce a snapshot");
    assert_eq!(merged.settings.len(), 2, "independent settings must merge");
    assert_eq!(merged.active_words().len(), 1, "custom word must survive merge");
    assert!(device_b.history(20)?.len() >= 2, "history should be recoverable");

    let local = BTreeMap::from([("PageSize".into(), serde_json::json!("8"))]);
    let with_tombstone = merged.reconcile_local(
        local,
        &[LocalWord {
            code: "nihao".into(),
            word: "你好".into(),
            frequency: 1,
        }],
        device_b.device_id(),
        3,
    )?;
    assert!(with_tombstone.words.values().any(|word| word.deleted));

    fs::remove_dir_all(root)?;
    println!("native Git backup, two-device merge, history and deletion tombstone passed");
    Ok(())
}
