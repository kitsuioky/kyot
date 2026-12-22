use std::{
    fs,
    io,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

/// Desktop entry installed in `/usr/share/applications`.
pub const DESKTOP_ID: &str = "kyot.desktop";

pub fn config_home() -> PathBuf {
    #[cfg(target_os = "windows")]
    if let Some(path) = std::env::var_os("APPDATA") {
        return PathBuf::from(path);
    }
    std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").unwrap_or_else(|| ".".into())).join(".config")
        })
}

/// Configura o Kyot como terminal padrão para Dolphin/KDE, xdg-terminal-exec
/// XFCE/Thunar e gerenciadores GNOME/Cinnamon quando esses backends existirem.
pub fn configure_default_terminal() -> Result<(), String> {
    if !cfg!(target_os = "linux") || std::env::var_os("FLATPAK_ID").is_some() {
        return Err("Automatic default-terminal setup is currently Linux-only".into());
    }
    let cfg_home = config_home();
    fs::create_dir_all(&cfg_home).map_err(|e| format!("{}: {e}", cfg_home.display()))?;
    let mut errors = vec![];

    if let Err(e) = configure_kde(&cfg_home) {
        errors.push(format!("KDE: {e}"));
    }
    if let Err(e) = configure_xdg_terminals(&cfg_home) {
        errors.push(format!("xdg-terminal-exec: {e}"));
    }
    let data_home = std::env::var_os("XDG_DATA_HOME").filter(|s| !s.is_empty())
        .map(PathBuf::from).unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").unwrap_or_else(|| ".".into())).join(".local/share")
        });
    if let Err(e) = configure_xfce(&cfg_home, &data_home) {
        errors.push(format!("XFCE/Thunar: {e}"));
    }
    configure_gsettings();

    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("; "))
    }
}

fn configure_kde(cfg_home: &Path) -> io::Result<()> {
    let kwrite = |key: &str, value: &str| {
        Command::new("kwriteconfig6")
            .args(["--file", "kdeglobals", "--group", "General", "--key", key, value])
            .env("XDG_CONFIG_HOME", cfg_home)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    };
    let kwrite_ok = kwrite("TerminalApplication", "kyot") && kwrite("TerminalService", DESKTOP_ID);
    if !kwrite_ok {
        upsert_ini_keys(
            &cfg_home.join("kdeglobals"),
            "General",
            &[("TerminalApplication", "kyot"), ("TerminalService", DESKTOP_ID)],
        )?;
    }
    // kbuildsycoca6 é opcional; o KService atualiza o cache ao iniciar.
    let _ = Command::new("kbuildsycoca6")
        .arg("--noincremental")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    Ok(())
}

fn configure_xdg_terminals(cfg_home: &Path) -> io::Result<()> {
    let mut files = vec![cfg_home.join("xdg-terminals.list")];
    if let Ok(desktops) = std::env::var("XDG_CURRENT_DESKTOP") {
        for desktop in desktops.split(':').map(str::trim).filter(|s|
            !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')) {
            let path = cfg_home.join(format!("{}-xdg-terminals.list", desktop.to_ascii_lowercase()));
            if !files.contains(&path) {
                files.push(path);
            }
        }
    }
    for path in files {
        prepend_terminal_entry(&path, DESKTOP_ID)?;
    }
    Ok(())
}

fn configure_xfce(cfg_home: &Path, data_home: &Path) -> io::Result<()> {
    let config = cfg_home.join("xfce4");
    let helpers = data_home.join("xfce4/helpers");
    fs::create_dir_all(&config)?;
    fs::create_dir_all(&helpers)?;
    write_atomic(&helpers.join(DESKTOP_ID), include_bytes!("../assets/xfce4-helper.desktop"))?;
    // helpers.rc stores these keys at the root, not in an INI group.
    upsert_ini_keys(&config.join("helpers.rc"), "", &[("TerminalEmulator", "kyot")])
}

fn configure_gsettings() {
    // Versões antigas de Nautilus/Cinnamon ainda leem esses esquemas.
    for schema in [
        "org.gnome.desktop.default-applications.terminal",
        "org.cinnamon.desktop.default-applications.terminal",
        "org.mate.desktop.default-applications.terminal",
    ] {
        let Ok(keys) = Command::new("gsettings")
            .args(["list-keys", schema])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .output()
        else {
            return;
        };
        if !keys.status.success() {
            continue;
        }
        let keys = String::from_utf8_lossy(&keys.stdout);
        let has = |key: &str| keys.lines().any(|l| l.trim() == key);
        if has("exec") {
            let _ = Command::new("gsettings")
                .args(["set", schema, "exec", "kyot"])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
        if has("exec-arg") {
            let _ = Command::new("gsettings")
                .args(["set", schema, "exec-arg", "-e"])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
    }
}

/// Insere/atualiza chaves numa seção INI preservando o restante do arquivo.
fn upsert_ini_keys(path: &Path, section: &str, pairs: &[(&str, &str)]) -> io::Result<()> {
    let original = match fs::read_to_string(path) {
        Ok(s) => s,
        Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e),
    };
    let target = format!("[{section}]");
    let mut out: Vec<String> = vec![];
    let root_keys = section.is_empty();
    let mut in_target = root_keys;
    let mut found = root_keys;
    let mut missing_done = false;
    let mut updated = vec![false; pairs.len()];

    let append_missing = |out: &mut Vec<String>, updated: &[bool]| {
        for (i, (key, value)) in pairs.iter().enumerate() {
            if !updated[i] {
                out.push(format!("{key}={value}"));
            }
        }
    };

    for line in original.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            if in_target && !missing_done {
                append_missing(&mut out, &updated);
                missing_done = true;
            }
            in_target = !root_keys && trimmed == target;
            if in_target {
                found = true;
            }
            out.push(line.to_string());
            continue;
        }
        if in_target {
            if let Some((key, _)) = trimmed.split_once('=') {
                let key = key.trim();
                if let Some(i) = pairs.iter().position(|(k, _)| *k == key) {
                    out.push(format!("{key}={}", pairs[i].1));
                    updated[i] = true;
                    continue;
                }
            }
        }
        out.push(line.to_string());
    }
    if in_target && !missing_done {
        append_missing(&mut out, &updated);
    }
    if !found {
        if !out.is_empty() && !out.last().is_some_and(|l| l.trim().is_empty()) {
            out.push(String::new());
        }
        out.push(target);
        for (key, value) in pairs {
            out.push(format!("{key}={value}"));
        }
    }
    let mut text = out.join("\n");
    if !text.is_empty() {
        text.push('\n');
    }
    write_atomic(path, text.as_bytes())
}

/// Coloca o desktop entry no início da lista de terminais preferidos,
/// preservando os demais itens e comentários.
fn prepend_terminal_entry(path: &Path, id: &str) -> io::Result<()> {
    let original = match fs::read_to_string(path) {
        Ok(s) => s,
        Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e),
    };
    let mut out: Vec<String> = vec![];
    let mut inserted = false;
    for line in original.lines() {
        let trimmed = line.trim();
        if trimmed == id || trimmed.starts_with(&format!("{id}:")) {
            if !inserted {
                out.push(id.to_string());
                inserted = true;
            }
            continue;
        }
        if !inserted && (trimmed.is_empty() || trimmed.starts_with('#')) {
            out.push(line.to_string());
            continue;
        }
        if !inserted {
            out.push(id.to_string());
            inserted = true;
        }
        out.push(line.to_string());
    }
    if !inserted {
        out.push(id.to_string());
    }
    let mut text = out.join("\n");
    text.push('\n');
    write_atomic(path, text.as_bytes())
}

fn write_atomic(path: &Path, data: &[u8]) -> io::Result<()> {
    let dir = path.parent().unwrap_or_else(|| Path::new("."));
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("config");
    let tmp = dir.join(format!(".{name}.kyot-tmp-{}", std::process::id()));
    fs::write(&tmp, data)?;
    if let Ok(meta) = fs::metadata(path) {
        let _ = fs::set_permissions(&tmp, meta.permissions());
    }
    if let Err(e) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temp_dir() -> PathBuf {
        let d = std::env::temp_dir().join(format!(
            "kyot-setup-test-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn kde_config_preserves_unrelated_keys_and_updates_general() {
        let dir = temp_dir();
        let path = dir.join("kdeglobals");
        fs::write(
            &path,
            "[General]\nBrowserApplication=brave.desktop\nTerminalApplication=konsole\n\n[KDE]\nLookAndFeelPackage=breeze\n",
        )
        .unwrap();
        upsert_ini_keys(
            &path,
            "General",
            &[("TerminalApplication", "kyot"), ("TerminalService", DESKTOP_ID)],
        )
        .unwrap();
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.contains("BrowserApplication=brave.desktop\n"), "{text}");
        assert!(text.contains("LookAndFeelPackage=breeze\n"), "{text}");
        assert!(text.contains("TerminalApplication=kyot\n"), "{text}");
        assert!(text.contains("TerminalService=kyot.desktop\n"), "{text}");
        assert!(!text.contains("TerminalApplication=konsole"), "{text}");
        assert_eq!(text.matches("[General]").count(), 1, "{text}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn kde_config_adds_general_section_when_missing() {
        let dir = temp_dir();
        let path = dir.join("kdeglobals");
        fs::write(&path, "[KDE]\nSingleClick=false\n").unwrap();
        upsert_ini_keys(&path, "General", &[("TerminalApplication", "kyot")]).unwrap();
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.contains("[KDE]\nSingleClick=false\n"), "{text}");
        assert!(text.contains("[General]\nTerminalApplication=kyot\n"), "{text}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn xfce_helper_keeps_other_preferences_and_uses_root_keys() {
        let dir = temp_dir();
        let config = dir.join("config");
        let data = dir.join("data");
        fs::create_dir_all(config.join("xfce4")).unwrap();
        let path = config.join("xfce4/helpers.rc");
        fs::write(&path, "WebBrowser=firefox\nTerminalEmulator=xfce4-terminal\nFileManager=thunar\n").unwrap();
        configure_xfce(&config, &data).unwrap();
        let value = fs::read_to_string(&path).unwrap();
        assert!(value.contains("TerminalEmulator=kyot\n"));
        assert!(value.contains("WebBrowser=firefox\n"));
        assert!(value.contains("FileManager=thunar\n"));
        assert!(!value.contains('['));
        assert!(fs::read_to_string(data.join("xfce4/helpers/kyot.desktop")).unwrap()
            .contains("X-XFCE-CommandsWithParameter=%B -e %s;"));
        configure_xfce(&config, &data).unwrap();
        assert_eq!(value, fs::read_to_string(&path).unwrap());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn xdg_terminal_list_puts_kyot_first_without_duplicates() {
        let dir = temp_dir();
        let path = dir.join("xdg-terminals.list");
        fs::write(
            &path,
            "# preferidos\nkonsole.desktop\nkyot.desktop\nalacritty.desktop\n",
        )
        .unwrap();
        prepend_terminal_entry(&path, DESKTOP_ID).unwrap();
        let text = fs::read_to_string(&path).unwrap();
        assert_eq!(
            text,
            "# preferidos\nkyot.desktop\nkonsole.desktop\nalacritty.desktop\n"
        );
        prepend_terminal_entry(&path, DESKTOP_ID).unwrap();
        let again = fs::read_to_string(&path).unwrap();
        assert_eq!(again, text);
        assert_eq!(again.matches("kyot.desktop").count(), 1);
        let _ = fs::remove_dir_all(&dir);
    }
}
