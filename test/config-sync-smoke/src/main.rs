use std::{collections::BTreeMap, fs};
use wowtype_config_sync::{
    BackupRepository, LocalWord, SyncDocument, SyncError, VersionedSetting, WordRecord,
};

fn word(code: &str, value: &str, frequency: u32) -> LocalWord {
    LocalWord {
        code: code.into(),
        word: value.into(),
        frequency,
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    if std::env::args().any(|arg| arg == "--platform-smoke") {
        return platform_smoke();
    }
    run_full_acceptance()
}

fn platform_smoke() -> Result<(), Box<dyn std::error::Error>> {
    let root = std::env::temp_dir().join(format!("wowtype-sync-smoke-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let remote_path = root.join("remote.git");
    let _bare = git2::Repository::init_bare(&remote_path)?;
    let device = BackupRepository::open(root.join("device"))?;
    device.snapshot(SyncDocument::empty(), "Platform smoke")?;
    device.add_remote("backup", remote_path.to_str().unwrap(), true)?;
    assert!(matches!(
        device.synchronize("backup", false),
        Err(SyncError::NetworkSyncDisabled)
    ));
    device.synchronize("backup", true)?;
    assert!(device.latest()?.is_some());
    drop(device);
    drop(_bare);
    fs::remove_dir_all(root)?;
    println!("native libgit2 backup and sync smoke passed");
    Ok(())
}

fn run_full_acceptance() -> Result<(), Box<dyn std::error::Error>> {
    let root = std::env::temp_dir().join(format!("wowtype-sync-smoke-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let remote_path = root.join("remote.git");
    let _bare = git2::Repository::init_bare(&remote_path)?;

    let device_a = BackupRepository::open(root.join("device-a"))?;
    let device_b = BackupRepository::open(root.join("device-b"))?;
    assert!(matches!(
        device_a.synchronize("missing", false),
        Err(SyncError::NetworkSyncDisabled)
    ));
    assert!(device_a
        .add_remote("bad-https", "https://user:secret@example.invalid/repo.git", true)
        .is_err());
    assert!(device_a
        .add_remote("bad-ssh", "ssh://user:secret@example.invalid/repo.git", true)
        .is_err());
    assert!(device_a
        .add_remote("public", "https://example.invalid/repo.git", false)
        .is_err());

    // Device A creates the initial offline snapshot and publishes it.
    let mut initial = SyncDocument::empty();
    initial.settings.insert(
        "PageSize".into(),
        VersionedSetting {
            value: serde_json::json!(7),
            changed_at_ms: 1,
            device_id: device_a.device_id().into(),
        },
    );
    let shared = word("nihao", "你好", 1);
    let shared_id = WordRecord::stable_id(&shared.code, &shared.word);
    initial.words.insert(
        shared_id.clone(),
        WordRecord {
            code: shared.code.clone(),
            word: shared.word.clone(),
            frequency: shared.frequency,
            deleted: false,
            changed_at_ms: 1,
            device_id: device_a.device_id().into(),
        },
    );
    device_a.snapshot(initial, "Initial backup")?;
    let original_commit = device_a.history(1)?.remove(0).id;
    device_a.add_remote("backup", remote_path.to_str().unwrap(), true)?;
    device_a.synchronize("backup", true)?;

    // Device B gets the baseline, then both devices go offline and make
    // independent settings and dictionary changes, including a same-word edit.
    device_b.add_remote("backup", remote_path.to_str().unwrap(), true)?;
    device_b.synchronize("backup", true)?;
    let mut doc_a = device_a.latest()?.unwrap();
    let mut doc_b = device_b.latest()?.unwrap();
    doc_a = doc_a.reconcile_local(
        BTreeMap::from([("PageSize".into(), serde_json::json!(8))]),
        &[word("nihao", "你好", 2), word("zaoan", "早安", 1)],
        device_a.device_id(),
        10,
    )?;
    doc_b = doc_b.reconcile_local(
        BTreeMap::from([("InputScheme".into(), serde_json::json!("Shuangpin"))]),
        &[word("nihao", "你好", 3), word("wanan", "晚安", 1)],
        device_b.device_id(),
        11,
    )?;
    device_a.snapshot(doc_a, "Device A offline edits")?;
    device_b.snapshot(doc_b, "Device B offline edits")?;

    // Push each offline branch through the same engine, then converge A again.
    device_a.synchronize("backup", true)?;
    device_b.synchronize("backup", true)?;
    device_a.synchronize("backup", true)?;
    let merged = device_a.latest()?.expect("sync should produce a snapshot");
    let active = merged.active_words();
    assert_eq!(active.len(), 3, "both independent word additions must merge");
    assert!(merged.settings.contains_key("PageSize"));
    assert!(merged.settings.contains_key("InputScheme"));
    assert_eq!(
        merged.words.get(&shared_id).unwrap().frequency,
        3,
        "later concurrent edit must resolve deterministically"
    );
    assert!(device_a.history(20)?.len() >= 5, "history should be recoverable");

    // Restoring an earlier version creates a new rollback point and restores
    // the prior dictionary content instead of deleting the history.
    device_a.restore(&original_commit, merged.clone())?;
    assert_eq!(device_a.latest()?.unwrap().active_words().len(), 1);
    assert!(device_a.history(20)?.len() >= 2);

    // A local deletion is represented as a tombstone and survives a later merge.
    let restored = device_a.latest()?.unwrap();
    let deleted = restored.reconcile_local(BTreeMap::new(), &[], device_a.device_id(), 100)?;
    assert!(deleted.words.values().any(|entry| entry.deleted));
    let after_delete = restored.merge(&deleted)?;
    assert!(after_delete.active_words().is_empty());

    // Remote deletion/network failure must not remove the last local snapshot.
    let before_failure = device_a.latest()?.unwrap();
    drop(_bare);
    fs::remove_dir_all(&remote_path)?;
    assert!(device_a.synchronize("backup", true).is_err());
    assert_eq!(device_a.latest()?.unwrap(), before_failure);

    drop(device_b);
    drop(device_a);
    fs::remove_dir_all(root)?;
    println!("offline multi-device merge, conflict resolution, tombstones, history, restore, disabled network, and remote deletion passed");
    Ok(())
}
