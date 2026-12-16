use base64::{Engine as _, engine::general_purpose::STANDARD};
use image::ImageFormat;
use std::collections::HashMap;
use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

#[derive(Debug, Clone)]
pub struct DesktopAppEntry {
    pub id: String,
    pub name: String,
    pub exec: String,
    pub icon_name: String,
    pub icon_base64: Option<String>,
}

/// Scans standard XDG application directories for launchable GUI apps.
pub fn scan_desktop_apps() -> Vec<DesktopAppEntry> {
    let mut dirs_to_scan: Vec<PathBuf> = vec![
        PathBuf::from("/usr/share/applications"),
        PathBuf::from("/usr/local/share/applications"),
    ];
    if let Some(data_dir) = dirs::data_dir() {
        dirs_to_scan.push(data_dir.join("applications"));
    }
    if let Some(home) = dirs::home_dir() {
        dirs_to_scan.push(home.join(".local/share/flatpak/exports/share/applications"));
    }

    let icon_index = build_icon_index();
    let mut seen_ids = HashMap::<String, DesktopAppEntry>::new();

    for dir in dirs_to_scan {
        if !dir.exists() {
            continue;
        }
        for entry in WalkDir::new(&dir).max_depth(2).into_iter().flatten() {
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) != Some("desktop") {
                continue;
            }
            if let Some(app) = parse_desktop_file(path, &icon_index) {
                seen_ids.entry(app.id.clone()).or_insert(app);
            }
        }
    }

    let mut apps: Vec<DesktopAppEntry> = seen_ids.into_values().collect();
    apps.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    apps
}

fn parse_desktop_file(
    path: &Path,
    icon_index: &HashMap<String, PathBuf>,
) -> Option<DesktopAppEntry> {
    let content = fs::read_to_string(path).ok()?;
    let mut in_desktop_entry = false;
    let mut name: Option<String> = None;
    let mut exec: Option<String> = None;
    let mut icon_name: Option<String> = None;
    let mut app_type: Option<String> = None;
    let mut no_display = false;
    let mut hidden = false;
    let mut terminal = false;

    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            in_desktop_entry = line == "[Desktop Entry]";
            continue;
        }
        if !in_desktop_entry {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            let key = k.trim();
            let val = v.trim();
            match key {
                "Type" => app_type = Some(val.to_string()),
                "Name" if name.is_none() => name = Some(val.to_string()),
                "Exec" => exec = Some(clean_exec_line(val)),
                "Icon" => icon_name = Some(val.to_string()),
                "NoDisplay" => no_display = val.eq_ignore_ascii_case("true"),
                "Hidden" => hidden = val.eq_ignore_ascii_case("true"),
                "Terminal" => terminal = val.eq_ignore_ascii_case("true"),
                _ => {}
            }
        }
    }

    if app_type.as_deref() != Some("Application") || no_display || hidden || terminal {
        return None;
    }

    let name = name?;
    let exec = exec?;
    if exec.is_empty() {
        return None;
    }
    let id = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(&name)
        .to_string();

    let icon_str = icon_name.unwrap_or_default();
    let icon_base64 = resolve_icon_base64(&icon_str, icon_index);

    Some(DesktopAppEntry {
        id,
        name,
        exec,
        icon_name: icon_str,
        icon_base64,
    })
}

#[cfg(test)]
mod tests {
    use super::clean_exec_line;

    #[test]
    fn strips_desktop_placeholders() {
        assert_eq!(clean_exec_line("firefox %u"), "firefox");
        assert_eq!(clean_exec_line("code --new-window %F"), "code --new-window");
    }
}

/// Strips freedesktop %U, %F, %u, %f, %i, %c, %k placeholders from Exec lines.
pub fn clean_exec_line(raw: &str) -> String {
    let mut parts = Vec::new();
    for token in raw.split_whitespace() {
        if matches!(
            token,
            "%u" | "%U"
                | "%f"
                | "%F"
                | "%i"
                | "%c"
                | "%k"
                | "%d"
                | "%D"
                | "%n"
                | "%N"
                | "%v"
                | "%m"
        ) {
            continue;
        }
        parts.push(token);
    }
    parts.join(" ")
}

fn build_icon_index() -> HashMap<String, PathBuf> {
    let mut index = HashMap::new();
    let roots = [
        PathBuf::from("/usr/share/icons/hicolor/128x128/apps"),
        PathBuf::from("/usr/share/icons/hicolor/96x96/apps"),
        PathBuf::from("/usr/share/icons/hicolor/64x64/apps"),
        PathBuf::from("/usr/share/icons/hicolor/256x256/apps"),
        PathBuf::from("/usr/share/icons/hicolor/48x48/apps"),
        PathBuf::from("/usr/share/pixmaps"),
    ];

    for root in roots {
        if !root.exists() {
            continue;
        }
        if let Ok(read_dir) = fs::read_dir(&root) {
            for entry in read_dir.flatten() {
                let p = entry.path();
                if p.extension().and_then(|s| s.to_str()) == Some("png")
                    && let Some(stem) = p.file_stem().and_then(|s| s.to_str())
                {
                    index.entry(stem.to_string()).or_insert(p);
                }
            }
        }
    }
    index
}

pub fn resolve_icon_base64(
    icon_name: &str,
    icon_index: &HashMap<String, PathBuf>,
) -> Option<String> {
    if icon_name.is_empty() {
        return None;
    }
    let path = if Path::new(icon_name).is_absolute() && Path::new(icon_name).exists() {
        PathBuf::from(icon_name)
    } else {
        icon_index.get(icon_name)?.clone()
    };

    if path.extension().and_then(|s| s.to_str()) != Some("png") {
        return None;
    }

    let img = image::open(&path).ok()?;
    let resized = img.resize(96, 96, image::imageops::FilterType::Triangle);
    let mut buf = Cursor::new(Vec::new());
    resized.write_to(&mut buf, ImageFormat::Png).ok()?;
    Some(STANDARD.encode(buf.into_inner()))
}

pub fn load_single_icon_base64(icon_name: &str) -> Option<String> {
    let index = build_icon_index();
    resolve_icon_base64(icon_name, &index)
}
