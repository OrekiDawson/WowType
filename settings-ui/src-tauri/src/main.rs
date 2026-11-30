use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    env,
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::{atomic::{AtomicBool, Ordering}, Mutex},
    thread,
    time::{Duration, Instant},
};
use serde_json::Value;
use tauri::{AppHandle, Manager};
use wowtype_config_sync::{providers::{ProviderAdapter, ProviderAdapterSet, RepositoryChoice}, BackupRepository, HistoryEntry, LocalWord, ProviderKind, SyncDocument};

static CONFIG_WRITE_LOCK: Mutex<()> = Mutex::new(());
static SYNC_OPERATION_LOCK: Mutex<()> = Mutex::new(());
static STOP_BACKGROUND_SYNC: AtomicBool = AtomicBool::new(false);
const AUTO_SYNC_INTERVAL: Duration = Duration::from_secs(15 * 60);

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CandidateSettings {
    layout: String,
    page_size: u8,
    font_size: u8,
    arrow_keys: String,
    page_keys_minus_equal: bool,
    page_keys_bracket: bool,
    page_keys_comma_period: bool,
    page_keys_tab: bool,
    select_keys: String,
    pick_char: bool,
    association: bool,
    input_scheme: String,
    shuangpin_scheme: String,
    shuangpin_show_keys: bool,
    shuangpin_abbrev: bool,
    wubi_auto_commit: bool,
    wubi_hint: bool,
    shift_toggle: String,
    initial_mode: String,
    window_mode: String,
    traditional: bool,
    punctuation_style: String,
    fuzzy: bool,
    fuzzy_pairs: BTreeMap<String, bool>,
    typo_correction: bool,
    rare_ext_chars: bool,
    inline_space_separator: bool,
    emoji_suggest: bool,
    emoji_key: String,
    voice: bool,
    voice_key: String,
    voice_silence_timeout: u32,
    voice_copy: bool,
    typing_stats: bool,
    settings_theme: String,
    settings_accent: String,
    font_size_editable: bool,
    platform: String,
}

impl Default for CandidateSettings {
    fn default() -> Self {
        Self {
            layout: "Horizontal".into(),
            page_size: 9,
            font_size: 17,
            arrow_keys: "Candidates".into(),
            page_keys_minus_equal: true,
            page_keys_bracket: false,
            page_keys_comma_period: false,
            page_keys_tab: false,
            select_keys: "Off".into(),
            pick_char: true,
            association: false,
            input_scheme: "Quanpin".into(),
            shuangpin_scheme: "Ziranma".into(),
            shuangpin_show_keys: false,
            shuangpin_abbrev: true,
            wubi_auto_commit: true,
            wubi_hint: true,
            shift_toggle: "Both".into(),
            initial_mode: "Chinese".into(),
            window_mode: "Same".into(),
            traditional: false,
            punctuation_style: "Fullwidth".into(),
            fuzzy: false,
            fuzzy_pairs: [
                ("FuzzyZh", true), ("FuzzyCh", true), ("FuzzySh", true), ("FuzzyNL", false),
                ("FuzzyFH", false), ("FuzzyRL", false), ("FuzzyAn", true), ("FuzzyEn", true),
                ("FuzzyIn", true), ("FuzzyIan", true), ("FuzzyUan", true), ("FuzzyUn", false),
                ("FuzzyAnAi", false), ("FuzzyHuangWang", false), ("FuzzyUnIong", false),
                ("FuzzyEngOng", false),
            ].into_iter().map(|(key, value)| (key.to_owned(), value)).collect(),
            typo_correction: true,
            rare_ext_chars: false,
            inline_space_separator: false,
            emoji_suggest: true,
            emoji_key: if cfg!(any(target_os = "macos", target_os = "windows")) {
                "Control+period".into()
            } else {
                "Super+period".into()
            },
            voice: true,
            voice_key: "Alt_R".into(),
            voice_silence_timeout: 1500,
            voice_copy: false,
            typing_stats: false,
            settings_theme: "System".into(),
            settings_accent: "Green".into(),
            font_size_editable: cfg!(any(target_os = "windows", target_os = "macos")),
            platform: env::consts::OS.into(),
        }
    }
}

fn config_path() -> Result<PathBuf, String> {
    if let Some(dir) = env::var_os("WOWTYPE_DATA_DIR") {
        return Ok(PathBuf::from(dir).join("wowtype.conf"));
    }
    #[cfg(target_os = "windows")]
    {
        let root = env::var_os("LOCALAPPDATA").ok_or("LOCALAPPDATA is unavailable")?;
        return Ok(PathBuf::from(root).join("WowType").join("wowtype.conf"));
    }
    #[cfg(target_os = "macos")]
    {
        let home = env::var_os("HOME").ok_or("HOME is unavailable")?;
        return Ok(PathBuf::from(home)
            .join("Library")
            .join("Application Support")
            .join("WowType")
            .join("wowtype.conf"));
    }
    #[cfg(target_os = "linux")]
    {
        let root = env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
            .ok_or("No configuration directory is available")?;
        return Ok(root
            .join("fcitx5")
            .join("conf")
            .join("wowtype.conf"));
    }
    #[allow(unreachable_code)]
    Err("This platform is not supported".into())
}

fn custom_words_path() -> Result<PathBuf, String> {
    if let Some(path) = env::var_os("WOWTYPE_CUSTOM") {
        return Ok(PathBuf::from(path));
    }
    if let Some(dir) = env::var_os("WOWTYPE_DATA_DIR") {
        return Ok(PathBuf::from(dir).join("custom.tsv"));
    }
    #[cfg(target_os = "windows")]
    {
        let root = env::var_os("LOCALAPPDATA").ok_or("LOCALAPPDATA is unavailable")?;
        return Ok(PathBuf::from(root).join("WowType").join("custom.tsv"));
    }
    #[cfg(not(target_os = "windows"))]
    {
        let root = env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share")))
            .ok_or("No data directory is available")?;
        return Ok(root.join("wowtype").join("custom.tsv"));
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct DailyStats {
    date: String,
    chars: u64,
    active_ms: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct StatsReport {
    enabled: bool,
    days: Vec<DailyStats>,
    total_chars: u64,
    active_ms: u64,
}

fn stats_paths() -> Result<(PathBuf, PathBuf), String> {
    let data = custom_words_path()?;
    let parent = data.parent().ok_or("Data directory is unavailable")?;
    Ok((parent.join("stats.json"), parent.join("stats.clear")))
}

fn read_clear_count(path: &Path) -> u64 {
    fs::read_to_string(path).ok().and_then(|value| value.trim().parse().ok()).unwrap_or(0)
}

#[tauri::command]
fn load_stats() -> Result<StatsReport, String> {
    let values = read_top_level(&config_path()?)?;
    let enabled = values.get("TypingStats").is_some_and(|value| value == "True");
    let (stats_file, clear_file) = stats_paths()?;
    let clear_count = read_clear_count(&clear_file);
    let raw = match fs::read(&stats_file) {
        Ok(bytes) if bytes.len() <= 16 * 1024 * 1024 => bytes,
        Ok(_) => Vec::new(),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(_) => Vec::new(),
    };
    let document: Value = serde_json::from_slice(&raw).unwrap_or(Value::Null);
    let active = document.get("cleared").and_then(Value::as_u64).unwrap_or(0) == clear_count;
    let entries = document.get("days").and_then(Value::as_object);
    let mut days = Vec::new();
    let mut total_chars = 0_u64;
    let mut active_ms = 0_u64;
    if active {
        if let Some(entries) = entries {
            for (date, data) in entries {
                if date.len() != 10 { continue; }
                let chars = data.get("chars").and_then(Value::as_u64).unwrap_or(0);
                let time = data.get("activeMs").and_then(Value::as_u64).unwrap_or(0);
                total_chars = total_chars.saturating_add(chars);
                active_ms = active_ms.saturating_add(time);
                days.push(DailyStats { date: date.clone(), chars, active_ms: time });
            }
        }
    }
    days.sort_by(|a, b| b.date.cmp(&a.date));
    days.truncate(30);
    Ok(StatsReport { enabled, days, total_chars, active_ms })
}

#[tauri::command]
fn clear_stats() -> Result<(), String> {
    let (stats_file, clear_file) = stats_paths()?;
    let next = read_clear_count(&clear_file).wrapping_add(1).max(1);
    let parent = clear_file.parent().ok_or("Data directory is unavailable")?;
    fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    let mut staged = tempfile::NamedTempFile::new_in(parent).map_err(|error| error.to_string())?;
    writeln!(staged, "{next}").map_err(|error| error.to_string())?;
    staged.as_file().sync_all().map_err(|error| error.to_string())?;
    staged.persist(&clear_file).map_err(|error| error.error.to_string())?;
    for path in [&stats_file, &stats_file.with_extension("json.bad")] {
        match fs::remove_file(path) {
            Ok(()) => {},
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {},
            Err(error) => return Err(error.to_string()),
        }
    }
    Ok(())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CustomWord {
    code: String,
    word: String,
}

#[tauri::command]
fn load_custom_words() -> Result<Vec<CustomWord>, String> {
    let path = custom_words_path()?;
    let raw = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error.to_string()),
    };
    Ok(raw.lines().filter_map(|line| {
        if line.is_empty() || line.starts_with('#') { return None; }
        let (code, word) = line.split_once('\t')?;
        if code.trim().is_empty() || word.trim().is_empty() { return None; }
        Some(CustomWord { code: code.trim().to_owned(), word: word.trim().to_owned() })
    }).collect())
}

#[tauri::command]
fn save_custom_words(words: Vec<CustomWord>) -> Result<(), String> {
    let _guard = CONFIG_WRITE_LOCK.lock().map_err(|_| "Configuration writer is unavailable")?;
    if words.len() > 100_000 { return Err("The custom word list is too large".into()); }
    let mut unique = BTreeSet::new();
    let mut output = String::from("# WowType custom words: code<TAB>word. Use \\\\n to add a line break in a word.\n");
    for item in words {
        let code = item.code.trim().replace('\'', " ").replace('’', " ");
        let code = code.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
        let word = item.word.trim();
        if code.is_empty() || word.is_empty()
            || code.chars().any(|ch| matches!(ch, '\t' | '\n' | '\r'))
            || word.chars().any(|ch| matches!(ch, '\t' | '\n' | '\r')) {
            return Err("Each custom word needs a code and a word without tabs or line breaks".into());
        }
        if !code.chars().all(|ch| ch.is_alphabetic() || ch == ' ') {
            return Err("Use Pinyin letters and spaces, or an alphabetic shortcut for the input code".into());
        }
        if code.len() > 128 || word.len() > 512 { return Err("A custom word entry is too long".into()); }
        if !unique.insert(word.to_owned()) { return Err("A word can only appear once in the list".into()); }
        output.push_str(&code);
        output.push('\t');
        output.push_str(word);
        output.push('\n');
    }
    let path = custom_words_path()?;
    let parent = path.parent().ok_or("Custom word path has no parent")?;
    fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    let mut staged = tempfile::NamedTempFile::new_in(parent).map_err(|error| error.to_string())?;
    staged.write_all(output.as_bytes()).map_err(|error| error.to_string())?;
    staged.as_file().sync_all().map_err(|error| error.to_string())?;
    staged.persist(path).map_err(|error| error.error.to_string())?;
    reload_input_method_config();
    Ok(())
}

fn read_top_level(path: &Path) -> Result<BTreeMap<String, String>, String> {
    let raw = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(error) => return Err(error.to_string()),
    };
    let mut result = BTreeMap::new();
    let mut in_section = false;
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            in_section = true;
            continue;
        }
        if in_section || trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with(';') {
            continue;
        }
        if let Some((key, value)) = line.split_once('=') {
            result.insert(key.trim().to_owned(), value.trim().trim_matches('"').to_owned());
        }
    }
    Ok(result)
}

#[tauri::command]
fn load_settings() -> Result<CandidateSettings, String> {
    let path = config_path()?;
    let values = read_top_level(&path)?;
    let mut settings = CandidateSettings::default();
    if let Some(value) = values.get("CandidateLayout") {
        if matches!(value.as_str(), "Horizontal" | "Vertical") {
            settings.layout.clone_from(value);
        }
    }
    if let Some(value) = values.get("PageSize").and_then(|v| v.parse::<u8>().ok()) {
        if (3..=9).contains(&value) {
            settings.page_size = value;
        }
    }
    if let Some(value) = values.get("CandidateFontSize").and_then(|v| v.parse::<u8>().ok()) {
        if (10..=40).contains(&value) {
            settings.font_size = value;
        }
    }
    if let Some(value) = values.get("ArrowKeys") {
        if matches!(value.as_str(), "Candidates" | "Caret") {
            settings.arrow_keys.clone_from(value);
        }
    }
    for (key, target) in [
        ("PageKeysMinusEqual", &mut settings.page_keys_minus_equal),
        ("PageKeysBracket", &mut settings.page_keys_bracket),
        ("PageKeysCommaPeriod", &mut settings.page_keys_comma_period),
        ("PageKeysTab", &mut settings.page_keys_tab),
        ("PickChar", &mut settings.pick_char),
        ("Association", &mut settings.association),
    ] {
        if let Some(value) = values.get(key) {
            match value.as_str() {
                "True" => *target = true,
                "False" => *target = false,
                _ => {}
            }
        }
    }
    if let Some(value) = values.get("SelectKeys") {
        if matches!(value.as_str(), "Off" | "Semicolon" | "SemicolonQuote") {
            settings.select_keys.clone_from(value);
        }
    }
    if let Some(value) = values.get("SettingsTheme") {
        if matches!(value.as_str(), "System" | "Light" | "Dark") {
            settings.settings_theme.clone_from(value);
        }
    }
    if let Some(value) = values.get("SettingsAccent") {
        if matches!(value.as_str(), "Green" | "Blue" | "Purple" | "Orange" | "Pink") {
            settings.settings_accent.clone_from(value);
        }
    }
    if let Some(value) = values.get("EmojiKey") {
        settings.emoji_key.clone_from(value);
    }
    if let Some(value) = values.get("VoiceKey") {
        settings.voice_key.clone_from(value);
    }
    if let Some(value) = values.get("VoiceSilenceTimeout").and_then(|value| value.parse::<u32>().ok()) {
        if value <= 60_000 {
            settings.voice_silence_timeout = value;
        }
    }
    for (key, target, allowed) in [
        ("InputScheme", &mut settings.input_scheme, &["Quanpin", "Shuangpin", "Wubi86"][..]),
        ("ShuangpinScheme", &mut settings.shuangpin_scheme, &["Ziranma", "Xiaohe", "Microsoft", "Sogou", "ABC", "Ziguang", "PinyinJiajia"][..]),
        ("ShiftToggle", &mut settings.shift_toggle, &["Both", "Left", "Right", "Off"][..]),
        ("InitialMode", &mut settings.initial_mode, &["Chinese", "English", "Last"][..]),
        ("WindowMode", &mut settings.window_mode, &["Same", "Chinese", "English"][..]),
        ("PunctuationStyle", &mut settings.punctuation_style, &["Fullwidth", "Halfwidth"][..]),
    ] {
        if let Some(value) = values.get(key) {
            if allowed.contains(&value.as_str()) {
                target.clone_from(value);
            }
        }
    }
    for (key, target) in [
        ("ShuangpinShowKeys", &mut settings.shuangpin_show_keys),
        ("ShuangpinAbbrev", &mut settings.shuangpin_abbrev),
        ("WubiAutoCommit", &mut settings.wubi_auto_commit),
        ("WubiHint", &mut settings.wubi_hint),
        ("Traditional", &mut settings.traditional),
        ("Fuzzy", &mut settings.fuzzy),
        ("TypoCorrection", &mut settings.typo_correction),
        ("RareExtChars", &mut settings.rare_ext_chars),
        ("InlineSpaceSeparator", &mut settings.inline_space_separator),
        ("EmojiSuggest", &mut settings.emoji_suggest),
        ("Voice", &mut settings.voice),
        ("VoiceCopy", &mut settings.voice_copy),
        ("TypingStats", &mut settings.typing_stats),
    ] {
        if let Some(value) = values.get(key) {
            match value.as_str() {
                "True" => *target = true,
                "False" => *target = false,
                _ => {}
            }
        }
    }
    for (key, target) in &mut settings.fuzzy_pairs {
        if let Some(value) = values.get(key) {
            match value.as_str() {
                "True" => *target = true,
                "False" => *target = false,
                _ => {}
            }
        }
    }
    Ok(settings)
}

#[tauri::command]
fn default_settings() -> CandidateSettings {
    CandidateSettings::default()
}

#[tauri::command]
fn save_setting(key: String, value: String) -> Result<(), String> {
    let _guard = CONFIG_WRITE_LOCK.lock().map_err(|_| "Configuration writer is unavailable")?;
    let mut allowed = BTreeMap::new();
    allowed.insert("CandidateLayout", BTreeSet::from(["Horizontal", "Vertical"]));
    allowed.insert("ArrowKeys", BTreeSet::from(["Candidates", "Caret"]));
    allowed.insert("SelectKeys", BTreeSet::from(["Off", "Semicolon", "SemicolonQuote"]));
    allowed.insert("SettingsTheme", BTreeSet::from(["System", "Light", "Dark"]));
    allowed.insert("SettingsAccent", BTreeSet::from(["Green", "Blue", "Purple", "Orange", "Pink"]));
    allowed.insert("InputScheme", BTreeSet::from(["Quanpin", "Shuangpin", "Wubi86"]));
    allowed.insert("ShuangpinScheme", BTreeSet::from(["Ziranma", "Xiaohe", "Microsoft", "Sogou", "ABC", "Ziguang", "PinyinJiajia"]));
    allowed.insert("ShiftToggle", BTreeSet::from(["Both", "Left", "Right", "Off"]));
    allowed.insert("InitialMode", BTreeSet::from(["Chinese", "English", "Last"]));
    allowed.insert("WindowMode", BTreeSet::from(["Same", "Chinese", "English"]));
    allowed.insert("PunctuationStyle", BTreeSet::from(["Fullwidth", "Halfwidth"]));
    let mut update = BTreeMap::new();
    if key == "EmojiKey" {
        if value.len() > 64 || !value.chars().all(|c| c.is_ascii_alphanumeric() || "_+.-".contains(c)) {
            return Err("Invalid shortcut value".into());
        }
        update.insert(key, value);
    } else if key == "VoiceKey" {
        if value.len() > 64 || !value.chars().all(|c| c.is_ascii_alphanumeric() || "_+.-".contains(c)) {
            return Err("Invalid shortcut value".into());
        }
        update.insert(key, value);
    } else if let Some(choices) = allowed.get(key.as_str()) {
        if !choices.contains(value.as_str()) {
            return Err("Invalid setting value".into());
        }
        update.insert(key, value);
    } else if matches!(
        key.as_str(),
        "PageKeysMinusEqual" | "PageKeysBracket" | "PageKeysCommaPeriod" | "PageKeysTab" | "PickChar" | "Association"
            | "ShuangpinShowKeys" | "ShuangpinAbbrev" | "WubiAutoCommit" | "WubiHint" | "Traditional" | "Fuzzy"
            | "FuzzyZh" | "FuzzyCh" | "FuzzySh" | "FuzzyNL" | "FuzzyFH" | "FuzzyRL" | "FuzzyAn" | "FuzzyEn"
            | "FuzzyIn" | "FuzzyIan" | "FuzzyUan" | "FuzzyUn" | "FuzzyAnAi" | "FuzzyHuangWang" | "FuzzyUnIong"
            | "FuzzyEngOng" | "TypoCorrection" | "RareExtChars" | "InlineSpaceSeparator" | "EmojiSuggest" | "Voice" | "VoiceCopy" | "TypingStats"
    ) {
        if !matches!(value.as_str(), "True" | "False") {
            return Err("Invalid boolean setting".into());
        }
        update.insert(key, value);
    } else if key == "PageSize" {
        let number = value.parse::<u8>().map_err(|_| "Invalid candidate page size")?;
        if !(3..=9).contains(&number) {
            return Err("Candidate page size must be between 3 and 9".into());
        }
        update.insert(key, value);
    } else if key == "CandidateFontSize" && cfg!(any(target_os = "windows", target_os = "macos")) {
        let number = value.parse::<u8>().map_err(|_| "Invalid candidate font size")?;
        if !(10..=40).contains(&number) {
            return Err("Candidate font size must be between 10 and 40".into());
        }
        update.insert(key, value);
    } else if key == "VoiceSilenceTimeout" {
        let number = value.parse::<u32>().map_err(|_| "Invalid speech timeout")?;
        if number > 60_000 {
            return Err("Speech timeout must not exceed 60 seconds".into());
        }
        update.insert(key, value);
    } else {
        return Err("Setting is not editable here".into());
    }
    write_updates(&config_path()?, &update)?;
    reload_input_method_config();
    Ok(())
}

fn write_updates(path: &Path, updates: &BTreeMap<String, String>) -> Result<(), String> {
    let raw = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(error) => return Err(error.to_string()),
    };
    let mut output = Vec::new();
    let mut in_section = false;
    let mut written = BTreeSet::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            in_section = true;
        }
        if !in_section {
            if let Some((key, _)) = line.split_once('=') {
                let key = key.trim();
                if let Some(value) = updates.get(key) {
                    output.push(format!("{key}={value}"));
                    written.insert(key.to_owned());
                    continue;
                }
            }
        }
        output.push(line.to_owned());
    }
    for (key, value) in updates {
        if !written.contains(key) {
            output.push(format!("{key}={value}"));
        }
    }
    let mut text = output.join("\n");
    if !text.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
    let parent = path.parent().ok_or("Configuration path has no parent")?;
    fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    let mut staged = tempfile::NamedTempFile::new_in(parent).map_err(|error| error.to_string())?;
    staged.write_all(text.as_bytes()).map_err(|error| error.to_string())?;
    staged.as_file().sync_all().map_err(|error| error.to_string())?;
    staged.persist(path).map_err(|error| error.error.to_string())?;
    Ok(())
}

fn reload_input_method_config() {
    #[cfg(target_os = "linux")]
    {
        use std::process::{Command, Stdio};
        let _ = Command::new("gdbus")
            .args([
                "call", "--session",
                "--dest", "org.fcitx.Fcitx5",
                "--object-path", "/controller",
                "--method", "org.fcitx.Fcitx.Controller1.ReloadAddonConfig",
                "wowtype",
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
    }
}

#[tauri::command]
fn platform_name() -> &'static str {
    env::consts::OS
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[serde(default)]
struct SyncPreferences {
    network_sync_enabled: bool,
    automatic_sync_enabled: bool,
    remote_name: Option<String>,
    last_sync_at_ms: Option<u64>,
    last_sync_error: Option<String>,
}

impl Default for SyncPreferences {
    fn default() -> Self {
        Self {
            network_sync_enabled: false,
            automatic_sync_enabled: false,
            remote_name: None,
            last_sync_at_ms: None,
            last_sync_error: None,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct SyncStatus {
    network_sync_enabled: bool,
    automatic_sync_enabled: bool,
    remote_name: Option<String>,
    last_sync_at_ms: Option<u64>,
    last_sync_error: Option<String>,
    local_backup_path: String,
    latest_backup: Option<HistoryEntry>,
}

fn sync_repository_path(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(app
        .path()
        .app_data_dir()
        .map_err(|error| error.to_string())?
        .join("git-sync"))
}

fn sync_preferences_path(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(app
        .path()
        .app_config_dir()
        .map_err(|error| error.to_string())?
        .join("git-sync.json"))
}

fn load_sync_preferences(app: &AppHandle) -> Result<SyncPreferences, String> {
    let path = sync_preferences_path(app)?;
    match fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|error| error.to_string()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            Ok(SyncPreferences::default())
        }
        Err(error) => Err(error.to_string()),
    }
}

fn save_sync_preferences(app: &AppHandle, value: &SyncPreferences) -> Result<(), String> {
    let path = sync_preferences_path(app)?;
    let parent = path.parent().ok_or("Sync preference path has no parent")?;
    fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    let mut staged = tempfile::NamedTempFile::new_in(parent).map_err(|error| error.to_string())?;
    serde_json::to_writer(&mut staged, value).map_err(|error| error.to_string())?;
    staged
        .as_file()
        .sync_all()
        .map_err(|error| error.to_string())?;
    staged
        .persist(path)
        .map_err(|error| error.error.to_string())?;
    Ok(())
}

const SYNCABLE_SETTINGS: &[&str] = &[
    "CandidateLayout",
    "PageSize",
    "CandidateFontSize",
    "ArrowKeys",
    "PageKeysMinusEqual",
    "PageKeysBracket",
    "PageKeysCommaPeriod",
    "PageKeysTab",
    "SelectKeys",
    "PickChar",
    "Association",
    "InputScheme",
    "ShuangpinScheme",
    "ShuangpinShowKeys",
    "ShuangpinAbbrev",
    "WubiAutoCommit",
    "WubiHint",
    "ShiftToggle",
    "InitialMode",
    "WindowMode",
    "Traditional",
    "PunctuationStyle",
    "Fuzzy",
    "FuzzyZh",
    "FuzzyCh",
    "FuzzySh",
    "FuzzyNL",
    "FuzzyFH",
    "FuzzyRL",
    "FuzzyAn",
    "FuzzyEn",
    "FuzzyIn",
    "FuzzyIan",
    "FuzzyUan",
    "FuzzyUn",
    "FuzzyAnAi",
    "FuzzyHuangWang",
    "FuzzyUnIong",
    "FuzzyEngOng",
    "TypoCorrection",
    "RareExtChars",
    "InlineSpaceSeparator",
    "EmojiSuggest",
    "EmojiKey",
    "Voice",
    "VoiceKey",
    "VoiceSilenceTimeout",
    "VoiceCopy",
    "TypingStats",
    "SettingsTheme",
    "SettingsAccent",
];

fn local_sync_document(repo: &BackupRepository) -> Result<SyncDocument, String> {
    let previous = repo
        .latest()
        .map_err(|error| error.to_string())?
        .unwrap_or_else(SyncDocument::empty);
    let config = read_top_level(&config_path()?)?;
    let mut settings = BTreeMap::new();
    for key in SYNCABLE_SETTINGS {
        if let Some(value) = config.get(*key) {
            settings.insert((*key).to_owned(), Value::String(value.clone()));
        }
    }
    let words = load_custom_words()?
        .into_iter()
        .map(|word| LocalWord {
            code: word.code,
            word: word.word,
            frequency: 1,
        })
        .collect::<Vec<_>>();
    previous
        .reconcile_local(
            settings,
            &words,
            repo.device_id(),
            wowtype_config_sync::now_ms().map_err(|error| error.to_string())?,
        )
        .map_err(|error| error.to_string())
}

fn apply_sync_document(document: &SyncDocument) -> Result<(), String> {
    document.validate().map_err(|error| error.to_string())?;
    let mut updates = BTreeMap::new();
    for (key, setting) in &document.settings {
        if !SYNCABLE_SETTINGS.contains(&key.as_str()) {
            continue;
        }
        let Some(value) = setting.value.as_str() else {
            continue;
        };
        validate_synced_setting(key, value)?;
        updates.insert(key.clone(), value.to_owned());
    }
    let words = document
        .active_words()
        .into_iter()
        .map(|word| CustomWord {
            code: word.code,
            word: word.word,
        })
        .collect();
    save_custom_words(words)?;
    if !updates.is_empty() {
        write_updates(&config_path()?, &updates)?;
    }
    reload_input_method_config();
    Ok(())
}

fn validate_synced_setting(key: &str, value: &str) -> Result<(), String> {
    let choices: Option<&[&str]> = match key {
        "CandidateLayout" => Some(&["Horizontal", "Vertical"]),
        "ArrowKeys" => Some(&["Candidates", "Caret"]),
        "SelectKeys" => Some(&["Off", "Semicolon", "SemicolonQuote"]),
        "SettingsTheme" => Some(&["System", "Light", "Dark"]),
        "SettingsAccent" => Some(&["Green", "Blue", "Purple", "Orange", "Pink"]),
        "InputScheme" => Some(&["Quanpin", "Shuangpin", "Wubi86"]),
        "ShuangpinScheme" => Some(&[
            "Ziranma",
            "Xiaohe",
            "Microsoft",
            "Sogou",
            "ABC",
            "Ziguang",
            "PinyinJiajia",
        ]),
        "ShiftToggle" => Some(&["Both", "Left", "Right", "Off"]),
        "InitialMode" => Some(&["Chinese", "English", "Last"]),
        "WindowMode" => Some(&["Same", "Chinese", "English"]),
        "PunctuationStyle" => Some(&["Fullwidth", "Halfwidth"]),
        _ => None,
    };
    if let Some(choices) = choices {
        if !choices.contains(&value) {
            return Err(format!("Remote backup contains an invalid value for {key}"));
        }
    } else if matches!(
        key,
        "PageKeysMinusEqual"
            | "PageKeysBracket"
            | "PageKeysCommaPeriod"
            | "PageKeysTab"
            | "PickChar"
            | "Association"
            | "ShuangpinShowKeys"
            | "ShuangpinAbbrev"
            | "WubiAutoCommit"
            | "WubiHint"
            | "Traditional"
            | "Fuzzy"
            | "FuzzyZh"
            | "FuzzyCh"
            | "FuzzySh"
            | "FuzzyNL"
            | "FuzzyFH"
            | "FuzzyRL"
            | "FuzzyAn"
            | "FuzzyEn"
            | "FuzzyIn"
            | "FuzzyIan"
            | "FuzzyUan"
            | "FuzzyUn"
            | "FuzzyAnAi"
            | "FuzzyHuangWang"
            | "FuzzyUnIong"
            | "FuzzyEngOng"
            | "TypoCorrection"
            | "RareExtChars"
            | "InlineSpaceSeparator"
            | "EmojiSuggest"
            | "Voice"
            | "VoiceCopy"
            | "TypingStats"
    ) {
        if !matches!(value, "True" | "False") {
            return Err(format!("Remote backup contains an invalid value for {key}"));
        }
    } else if key == "PageSize" {
        let number = value
            .parse::<u8>()
            .map_err(|_| "Remote backup contains an invalid candidate count")?;
        if !(3..=9).contains(&number) {
            return Err("Remote backup contains an invalid candidate count".into());
        }
    } else if key == "CandidateFontSize" {
        let number = value
            .parse::<u8>()
            .map_err(|_| "Remote backup contains an invalid candidate font size")?;
        if !(10..=40).contains(&number) {
            return Err("Remote backup contains an invalid candidate font size".into());
        }
    } else if key == "VoiceSilenceTimeout" {
        if value
            .parse::<u32>()
            .map(|number| number > 60_000)
            .unwrap_or(true)
        {
            return Err("Remote backup contains an invalid voice timeout".into());
        }
    } else if matches!(key, "EmojiKey" | "VoiceKey") {
        if value.len() > 64
            || !value
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || "_+.-".contains(ch))
        {
            return Err(format!(
                "Remote backup contains an invalid shortcut for {key}"
            ));
        }
    }
    Ok(())
}

#[tauri::command]
fn git_sync_status(app: AppHandle) -> Result<SyncStatus, String> {
    let preferences = load_sync_preferences(&app)?;
    let path = sync_repository_path(&app)?;
    let latest_backup = if path.join(".git").exists() {
        BackupRepository::open(&path)
            .map_err(|error| error.to_string())?
            .history(1)
            .map_err(|error| error.to_string())?
            .into_iter()
            .next()
    } else {
        None
    };
    Ok(SyncStatus {
        network_sync_enabled: preferences.network_sync_enabled,
        automatic_sync_enabled: preferences.automatic_sync_enabled,
        remote_name: preferences.remote_name,
        last_sync_at_ms: preferences.last_sync_at_ms,
        last_sync_error: preferences.last_sync_error,
        local_backup_path: path.to_string_lossy().into_owned(),
        latest_backup,
    })
}

#[tauri::command]
fn git_sync_backup_now(app: AppHandle) -> Result<HistoryEntry, String> {
    let path = sync_repository_path(&app)?;
    let repo = BackupRepository::open(&path).map_err(|error| error.to_string())?;
    let document = local_sync_document(&repo)?;
    repo.snapshot(document, "Local WowType backup")
        .map_err(|error| error.to_string())?;
    repo.history(1)
        .map_err(|error| error.to_string())?
        .into_iter()
        .next()
        .ok_or_else(|| "Backup was created but could not be read".into())
}

#[tauri::command]
fn git_sync_add_remote(
    app: AppHandle,
    name: String,
    url: String,
    secret: Option<String>,
    private_confirmed: bool,
) -> Result<(), String> {
    let path = sync_repository_path(&app)?;
    let repo = BackupRepository::open(&path).map_err(|error| error.to_string())?;
    repo.add_remote(&name, &url, private_confirmed)
        .map_err(|error| error.to_string())?;
    if let Some(secret) = secret.filter(|secret| !secret.is_empty()) {
        repo.save_secret(&name, &secret)
            .map_err(|error| error.to_string())?;
    }
    let mut preferences = load_sync_preferences(&app)?;
    preferences.remote_name = Some(name);
    save_sync_preferences(&app, &preferences)
}

#[tauri::command]
fn git_sync_set_network_enabled(app: AppHandle, enabled: bool) -> Result<(), String> {
    let mut preferences = load_sync_preferences(&app)?;
    preferences.network_sync_enabled = enabled;
    if !enabled {
        preferences.automatic_sync_enabled = false;
    }
    save_sync_preferences(&app, &preferences)
}

#[tauri::command]
fn git_sync_set_automatic_enabled(app: AppHandle, enabled: bool) -> Result<(), String> {
    let mut preferences = load_sync_preferences(&app)?;
    if enabled && (!preferences.network_sync_enabled || preferences.remote_name.is_none()) {
        return Err("Enable network sync and connect a remote before enabling automatic sync".into());
    }
    preferences.automatic_sync_enabled = enabled;
    save_sync_preferences(&app, &preferences)
}

fn synchronize_remote(app: &AppHandle) -> Result<HistoryEntry, String> {
    let preferences = load_sync_preferences(&app)?;
    if !preferences.network_sync_enabled {
        return Err("Network sync is turned off".into());
    }
    let name = preferences
        .remote_name
        .ok_or("Choose a remote repository first")?;
    let path = sync_repository_path(&app)?;
    let repo = BackupRepository::open(&path).map_err(|error| error.to_string())?;
    let local = local_sync_document(&repo)?;
    repo.snapshot(local, "Before synchronization")
        .map_err(|error| error.to_string())?;
    repo.synchronize(&name, preferences.network_sync_enabled)
        .map_err(|error| error.to_string())?;
    let merged = repo
        .latest()
        .map_err(|error| error.to_string())?
        .ok_or("Remote returned no WowType backup")?;
    apply_sync_document(&merged)?;
    let entry = repo.history(1)
        .map_err(|error| error.to_string())?
        .into_iter()
        .next()
        .ok_or_else(|| "Sync completed but history could not be read".to_owned())?;
    let mut preferences = load_sync_preferences(app)?;
    preferences.last_sync_at_ms = Some(
        wowtype_config_sync::now_ms().map_err(|error| error.to_string())?,
    );
    preferences.last_sync_error = None;
    save_sync_preferences(app, &preferences)?;
    Ok(entry)
}

#[tauri::command]
fn git_sync_now(app: AppHandle) -> Result<HistoryEntry, String> {
    let _guard = SYNC_OPERATION_LOCK
        .lock()
        .map_err(|_| "Sync operation is unavailable")?;
    match synchronize_remote(&app) {
        Ok(entry) => Ok(entry),
        Err(error) => {
            if let Ok(mut preferences) = load_sync_preferences(&app) {
                preferences.last_sync_error = Some(error.clone());
                let _ = save_sync_preferences(&app, &preferences);
            }
            Err(error)
        }
    }
}

fn start_background_sync(app: AppHandle) {
    thread::spawn(move || {
        let mut last_attempt = Instant::now()
            .checked_sub(AUTO_SYNC_INTERVAL)
            .unwrap_or_else(Instant::now);
        while !STOP_BACKGROUND_SYNC.load(Ordering::Relaxed) {
            let started = Instant::now();
            while started.elapsed() < Duration::from_secs(30) {
                if STOP_BACKGROUND_SYNC.load(Ordering::Relaxed) {
                    return;
                }
                thread::sleep(Duration::from_secs(1));
            }
            let Ok(preferences) = load_sync_preferences(&app) else {
                continue;
            };
            if !preferences.network_sync_enabled || !preferences.automatic_sync_enabled {
                continue;
            }
            if last_attempt.elapsed() < AUTO_SYNC_INTERVAL {
                continue;
            }
            let Ok(_guard) = SYNC_OPERATION_LOCK.try_lock() else {
                continue;
            };
            last_attempt = Instant::now();
            if let Err(error) = synchronize_remote(&app) {
                if let Ok(mut preferences) = load_sync_preferences(&app) {
                    preferences.last_sync_error = Some(error);
                    let _ = save_sync_preferences(&app, &preferences);
                }
            }
        }
    });
}

#[tauri::command]
fn git_sync_history(app: AppHandle, limit: usize) -> Result<Vec<HistoryEntry>, String> {
    let path = sync_repository_path(&app)?;
    if !path.join(".git").exists() {
        return Ok(Vec::new());
    }
    BackupRepository::open(path)
        .map_err(|error| error.to_string())?
        .history(limit.min(100))
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn git_sync_restore(app: AppHandle, commit_id: String) -> Result<HistoryEntry, String> {
    let path = sync_repository_path(&app)?;
    let repo = BackupRepository::open(path).map_err(|error| error.to_string())?;
    let current = local_sync_document(&repo)?;
    repo.restore(&commit_id, current)
        .map_err(|error| error.to_string())?;
    let restored = repo
        .latest()
        .map_err(|error| error.to_string())?
        .ok_or("Selected backup could not be read")?;
    apply_sync_document(&restored)?;
    repo.history(1)
        .map_err(|error| error.to_string())?
        .into_iter()
        .next()
        .ok_or_else(|| "Restore completed but history could not be read".into())
}

#[tauri::command]
fn git_sync_remove_remote(app: AppHandle, name: String) -> Result<(), String> {
    let path = sync_repository_path(&app)?;
    let repo = BackupRepository::open(path).map_err(|error| error.to_string())?;
    repo.remove_remote(&name)
        .map_err(|error| error.to_string())?;
    let mut preferences = load_sync_preferences(&app)?;
    if preferences.remote_name.as_deref() == Some(&name) {
        preferences.remote_name = None;
        preferences.network_sync_enabled = false;
        preferences.automatic_sync_enabled = false;
    }
    save_sync_preferences(&app, &preferences)
}

fn create_provider_adapter(
    kind: &str,
    api_base: Option<&str>,
    namespace: Option<&str>,
) -> Result<ProviderAdapterSet, String> {
    let provider = match kind {
        "github" => ProviderKind::Github,
        "gitee" => ProviderKind::Gitee,
        "gitlab" => ProviderKind::Gitlab,
        "gitea" => ProviderKind::Gitea,
        "forgejo" => ProviderKind::Forgejo,
        "bitbucket" => ProviderKind::Bitbucket,
        _ => return Err("Choose a supported Git service".into()),
    };
    let api_base = api_base.filter(|value| !value.trim().is_empty());
    if let Some(api_base) = api_base {
        if !api_base.starts_with("https://")
            && !api_base.starts_with("http://localhost")
            && !api_base.starts_with("http://127.0.0.1")
        {
            return Err("Provider API addresses must use HTTPS".into());
        }
    }
    if provider == ProviderKind::Bitbucket && api_base.is_none() && namespace.is_none() {
        return Err("Enter a Bitbucket workspace".into());
    }
    ProviderAdapterSet::new(provider, api_base, namespace)
        .ok_or_else(|| "Enter the service API address when required".into())
}

#[tauri::command]
fn git_sync_provider_repositories(
    app: AppHandle,
    provider: String,
    api_base: Option<String>,
    namespace: Option<String>,
    credential_entry: String,
    token: String,
) -> Result<Vec<RepositoryChoice>, String> {
    let adapter = create_provider_adapter(&provider, api_base.as_deref(), namespace.as_deref())?;
    let repo =
        BackupRepository::open(sync_repository_path(&app)?).map_err(|error| error.to_string())?;
    repo.save_secret(&credential_entry, &token)
        .map_err(|error| error.to_string())?;
    adapter
        .list_repositories(&credential_entry, namespace.as_deref())
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn git_sync_provider_create_private(
    app: AppHandle,
    provider: String,
    api_base: Option<String>,
    namespace: Option<String>,
    credential_entry: String,
    token: String,
    remote_name: String,
    repository_name: String,
) -> Result<RepositoryChoice, String> {
    if credential_entry != remote_name {
        return Err("Use the same name for the provider credential and remote".into());
    }
    let adapter = create_provider_adapter(&provider, api_base.as_deref(), namespace.as_deref())?;
    let git =
        BackupRepository::open(sync_repository_path(&app)?).map_err(|error| error.to_string())?;
    git.save_secret(&credential_entry, &token)
        .map_err(|error| error.to_string())?;
    let repository = adapter
        .create_private_repository(&credential_entry, namespace.as_deref(), &repository_name)
        .map_err(|error| error.to_string())?;
    if !repository.private {
        return Err("The provider did not confirm a private repository".into());
    }
    git.save_secret(&remote_name, &token)
        .map_err(|error| error.to_string())?;
    git.add_remote(&remote_name, &repository.clone_url, true)
        .map_err(|error| error.to_string())?;
    let mut preferences = load_sync_preferences(&app)?;
    preferences.remote_name = Some(remote_name);
    save_sync_preferences(&app, &preferences)?;
    Ok(repository)
}

#[tauri::command]
fn git_sync_provider_add_existing(
    app: AppHandle,
    provider: String,
    api_base: Option<String>,
    namespace: Option<String>,
    credential_entry: String,
    remote_name: String,
    clone_url: String,
) -> Result<(), String> {
    if credential_entry != remote_name {
        return Err("Use the same name for the provider credential and remote".into());
    }
    let adapter = create_provider_adapter(&provider, api_base.as_deref(), namespace.as_deref())?;
    let repositories = adapter
        .list_repositories(&credential_entry, namespace.as_deref())
        .map_err(|error| error.to_string())?;
    let selected = repositories
        .iter()
        .find(|repository| repository.private && repository.clone_url == clone_url)
        .ok_or("Choose a private repository from the refreshed service list")?;
    let git =
        BackupRepository::open(sync_repository_path(&app)?).map_err(|error| error.to_string())?;
    git.add_remote(&remote_name, &selected.clone_url, true)
        .map_err(|error| error.to_string())?;
    git.copy_secret(&credential_entry, &remote_name)
        .map_err(|error| error.to_string())?;
    let mut preferences = load_sync_preferences(&app)?;
    preferences.remote_name = Some(remote_name);
    save_sync_preferences(&app, &preferences)
}


fn main() {
    let app = tauri::Builder::default()
        .setup(|app| {
            if let Some(window) = app.get_webview_window("main") {
                window.set_decorations(cfg!(target_os = "macos"))?;
            }
            start_background_sync(app.handle().clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            load_settings,
            default_settings,
            save_setting,
            load_custom_words,
            save_custom_words,
            load_stats,
            clear_stats,
            platform_name,
            git_sync_status,
            git_sync_backup_now,
            git_sync_add_remote,
            git_sync_set_network_enabled,
            git_sync_set_automatic_enabled,
            git_sync_now,
            git_sync_history,
            git_sync_restore,
            git_sync_remove_remote,
            git_sync_provider_repositories,
            git_sync_provider_create_private,
            git_sync_provider_add_existing
        ])
        .build(tauri::generate_context!())
        .expect("failed to build WowType Settings");
    app.run(|_, event| {
            if matches!(event, tauri::RunEvent::Exit) {
                STOP_BACKGROUND_SYNC.store(true, Ordering::Relaxed);
            }
        });
}
