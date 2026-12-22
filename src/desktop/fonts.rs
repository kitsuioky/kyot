use std::path::PathBuf;

#[cfg(target_os = "linux")]
pub fn find(pattern: &str) -> Option<(PathBuf, u32, String)> {
    let output = std::process::Command::new("fc-match")
        .args(["-f", "%{file}\n%{index}\n%{family}", pattern]).output().ok()?;
    if !output.status.success() { return None; }
    let text = String::from_utf8_lossy(&output.stdout);
    let mut lines = text.lines();
    let file = lines.next()?;
    let index = lines.next().and_then(|n| n.parse().ok()).unwrap_or(0);
    let family = lines.next().unwrap_or("").to_owned();
    (!file.is_empty()).then(|| (PathBuf::from(file), index, family))
}

#[cfg(not(target_os = "linux"))]
pub fn find(pattern: &str) -> Option<(PathBuf, u32, String)> {
    use fontdb::{Database, Family, Query, Source, Style, Weight};
    static DB: std::sync::OnceLock<Database> = std::sync::OnceLock::new();
    let db = DB.get_or_init(|| {
        let mut db = Database::new();
        db.load_system_fonts();
        #[cfg(target_os = "windows")]
        db.set_monospace_family("Consolas");
        #[cfg(target_os = "macos")]
        db.set_monospace_family("Menlo");
        db
    });
    let mut parts = pattern.split(':');
    let family = parts.next().unwrap_or("monospace");
    let families = [if family == "monospace" { Family::Monospace } else { Family::Name(family) }, Family::Monospace];
    let id = db.query(&Query {
        families: &families,
        weight: if pattern.contains(":bold") { Weight::BOLD } else { Weight::NORMAL },
        style: if pattern.contains(":italic") { Style::Italic } else { Style::Normal },
        ..Query::default()
    })?;
    let face = db.face(id)?;
    let path = match &face.source {
        Source::File(path) | Source::SharedFile(path, _) => path.clone(),
        Source::Binary(_) => return None,
    };
    Some((path, face.index, face.families.first().map(|f| f.0.clone()).unwrap_or_default()))
}
