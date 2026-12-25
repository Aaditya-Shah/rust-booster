//! Finds installed games from Steam, Epic Games and GOG, on every OS.

use crate::config::{Game, GameSource};
use crate::platform::home;
use std::path::{Path, PathBuf};

pub fn scan_all() -> Vec<Game> {
    let mut games = Vec::new();
    games.extend(scan_steam());
    games.extend(scan_epic());
    games.extend(scan_gog());
    games.sort_by_key(|g| g.name.to_lowercase());
    games.dedup_by(|a, b| a.id == b.id);
    games
}

// ---- Steam ---------------------------------------------------------------

fn steam_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    let h = home();
    if cfg!(windows) {
        #[cfg(windows)]
        if let Some(v) = crate::platform::reg_read(r"HKCU\Software\Valve\Steam", "SteamPath") {
            let p = v.split_once('|').map(|(_, p)| p).unwrap_or(&v).replace('/', "\\");
            roots.push(PathBuf::from(p));
        }
        roots.push(PathBuf::from(r"C:\Program Files (x86)\Steam"));
        roots.push(PathBuf::from(r"C:\Program Files\Steam"));
    } else if cfg!(target_os = "macos") {
        roots.push(h.join("Library/Application Support/Steam"));
    } else {
        roots.push(h.join(".steam/steam"));
        roots.push(h.join(".local/share/Steam"));
        roots.push(h.join(".var/app/com.valvesoftware.Steam/.local/share/Steam"));
        roots.push(h.join("snap/steam/common/.local/share/Steam"));
    }
    let mut out: Vec<PathBuf> = Vec::new();
    for r in roots {
        if r.join("steamapps").is_dir() {
            let canon = std::fs::canonicalize(&r).unwrap_or(r);
            if !out.contains(&canon) {
                out.push(canon);
            }
        }
    }
    out
}

/// Pulls every `"key" "value"` pair out of a Valve KeyValues file.
fn vdf_pairs(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for line in text.lines() {
        let mut tokens = Vec::new();
        let mut chars = line.trim().chars().peekable();
        while let Some(c) = chars.next() {
            if c == '"' {
                let mut s = String::new();
                while let Some(c2) = chars.next() {
                    match c2 {
                        '\\' => {
                            if let Some(n) = chars.next() {
                                s.push(n);
                            }
                        }
                        '"' => break,
                        _ => s.push(c2),
                    }
                }
                tokens.push(s);
            }
        }
        if tokens.len() == 2 {
            out.push((tokens[0].to_lowercase(), tokens[1].clone()));
        }
    }
    out
}

const STEAM_SKIP: [&str; 6] = ["proton", "steam linux runtime", "steamworks common", "steamvr", "pressure-vessel", "steam play"];

fn scan_steam() -> Vec<Game> {
    let mut games = Vec::new();
    for root in steam_roots() {
        let mut libs = vec![root.clone()];
        if let Ok(text) = std::fs::read_to_string(root.join("steamapps/libraryfolders.vdf")) {
            for (k, v) in vdf_pairs(&text) {
                if k == "path" {
                    let p = PathBuf::from(v);
                    if !libs.contains(&p) {
                        libs.push(p);
                    }
                }
            }
        }
        for lib in libs {
            let apps = lib.join("steamapps");
            let Ok(rd) = std::fs::read_dir(&apps) else { continue };
            for e in rd.flatten() {
                let name = e.file_name().to_string_lossy().into_owned();
                if !(name.starts_with("appmanifest_") && name.ends_with(".acf")) {
                    continue;
                }
                let Ok(text) = std::fs::read_to_string(e.path()) else { continue };
                let pairs = vdf_pairs(&text);
                let get = |k: &str| pairs.iter().find(|(a, _)| a == k).map(|(_, b)| b.clone());
                let (Some(appid), Some(title)) = (get("appid"), get("name")) else { continue };
                let lower = title.to_lowercase();
                if STEAM_SKIP.iter().any(|s| lower.contains(s)) || appid == "228980" {
                    continue;
                }
                let install_dir = get("installdir").map(|d| apps.join("common").join(d));
                games.push(Game {
                    id: format!("steam:{appid}"),
                    name: title,
                    source: GameSource::Steam,
                    install_dir,
                    exe: None,
                    launch_url: Some(format!("steam://rungameid/{appid}")),
                    favorite: false,
                    play_count: 0,
                    last_played: None,
                    total_minutes: 0,
                });
            }
        }
    }
    games
}

// ---- Epic ----------------------------------------------------------------

fn epic_manifest_dir() -> Option<PathBuf> {
    let p = if cfg!(windows) {
        let pd = std::env::var("ProgramData").unwrap_or_else(|_| r"C:\ProgramData".into());
        PathBuf::from(pd).join(r"Epic\EpicGamesLauncher\Data\Manifests")
    } else if cfg!(target_os = "macos") {
        home().join("Library/Application Support/Epic/EpicGamesLauncher/Data/Manifests")
    } else {
        // Heroic Games Launcher keeps Epic installs on Linux.
        return None;
    };
    p.is_dir().then_some(p)
}

fn scan_epic() -> Vec<Game> {
    let mut games = Vec::new();
    if let Some(dir) = epic_manifest_dir() {
        if let Ok(rd) = std::fs::read_dir(dir) {
            for e in rd.flatten() {
                if e.path().extension().map(|x| x != "item").unwrap_or(true) {
                    continue;
                }
                let Ok(text) = std::fs::read_to_string(e.path()) else { continue };
                let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) else { continue };
                let s = |k: &str| v.get(k).and_then(|x| x.as_str()).map(String::from);
                let (Some(name), Some(app)) = (s("DisplayName"), s("AppName")) else { continue };
                if v.get("bIsApplication").and_then(|b| b.as_bool()) == Some(false) {
                    continue;
                }
                let install = s("InstallLocation").map(PathBuf::from);
                let exe = match (&install, s("LaunchExecutable")) {
                    (Some(i), Some(l)) => Some(i.join(l)),
                    _ => None,
                };
                games.push(Game {
                    id: format!("epic:{app}"),
                    name,
                    source: GameSource::Epic,
                    install_dir: install,
                    exe,
                    launch_url: Some(format!("com.epicgames.launcher://apps/{app}?action=launch&silent=true")),
                    favorite: false,
                    play_count: 0,
                    last_played: None,
                    total_minutes: 0,
                });
            }
        }
    }
    games.extend(scan_heroic());
    games
}

/// Heroic Games Launcher (Linux/macOS) stores Epic and GOG installs in JSON.
fn scan_heroic() -> Vec<Game> {
    let mut games = Vec::new();
    let base = if cfg!(target_os = "macos") {
        home().join("Library/Application Support/heroic")
    } else if cfg!(target_os = "linux") {
        home().join(".config/heroic")
    } else {
        return games;
    };
    let installed = base.join("legendaryConfig/legendary/installed.json");
    if let Ok(text) = std::fs::read_to_string(installed) {
        if let Ok(serde_json::Value::Object(map)) = serde_json::from_str::<serde_json::Value>(&text) {
            for (app, v) in map {
                let s = |k: &str| v.get(k).and_then(|x| x.as_str()).map(String::from);
                let Some(name) = s("title") else { continue };
                let install = s("install_path").map(PathBuf::from);
                let exe = match (&install, s("executable")) {
                    (Some(i), Some(e)) => Some(i.join(e)),
                    _ => None,
                };
                games.push(Game {
                    id: format!("epic:{app}"),
                    name,
                    source: GameSource::Epic,
                    install_dir: install,
                    exe: None.or(if cfg!(target_os = "macos") { exe } else { None }),
                    launch_url: Some(format!("heroic://launch/legendary/{app}")),
                    favorite: false,
                    play_count: 0,
                    last_played: None,
                    total_minutes: 0,
                });
            }
        }
    }
    games
}

// ---- GOG -----------------------------------------------------------------

fn scan_gog() -> Vec<Game> {
    #[allow(unused_mut)]
    let mut games = Vec::new();
    #[cfg(windows)]
    {
        use crate::platform::run;
        for key in [r"HKLM\SOFTWARE\WOW6432Node\GOG.com\Games", r"HKLM\SOFTWARE\GOG.com\Games"] {
            let Ok(out) = run("reg", &["query", key, "/s"]) else { continue };
            let mut cur: Option<(String, Option<String>, Option<String>, Option<String>)> = None;
            let flush = |c: Option<(String, Option<String>, Option<String>, Option<String>)>, games: &mut Vec<Game>| {
                if let Some((id, name, path, exe)) = c {
                    if let Some(name) = name {
                        games.push(Game {
                            id: format!("gog:{id}"),
                            name,
                            source: GameSource::Gog,
                            install_dir: path.map(PathBuf::from),
                            exe: exe.map(PathBuf::from),
                            launch_url: None,
                            favorite: false,
                            play_count: 0,
                            last_played: None,
                            total_minutes: 0,
                        });
                    }
                }
            };
            for line in out.lines() {
                if line.starts_with("HKEY_") {
                    flush(cur.take(), &mut games);
                    let id = line.rsplit('\\').next().unwrap_or("").to_string();
                    cur = Some((id, None, None, None));
                } else if let Some(c) = cur.as_mut() {
                    let parts: Vec<&str> = line.trim().splitn(3, "    ").collect();
                    if parts.len() == 3 {
                        let v = parts[2].trim().to_string();
                        match parts[0].trim() {
                            "gameName" => c.1 = Some(v),
                            "path" => c.2 = Some(v),
                            "exe" => c.3 = Some(v),
                            _ => {}
                        }
                    }
                }
            }
            flush(cur.take(), &mut games);
            if !games.is_empty() {
                break;
            }
        }
    }
    games
}

pub fn manual_game(exe: &Path) -> Game {
    let name = exe
        .file_stem()
        .map(|s| s.to_string_lossy().replace(['_', '-'], " "))
        .unwrap_or_else(|| "Game".into());
    Game {
        id: format!("manual:{}", exe.display()),
        name,
        source: GameSource::Manual,
        install_dir: exe.parent().map(Path::to_path_buf),
        exe: Some(exe.to_path_buf()),
        launch_url: None,
        favorite: false,
        play_count: 0,
        last_played: None,
        total_minutes: 0,
    }
}

/// A stable hue per game, used to draw its tile.
pub fn hue_of(name: &str) -> f32 {
    let mut h: u32 = 2166136261;
    for b in name.bytes() {
        h ^= b as u32;
        h = h.wrapping_mul(16777619);
    }
    (h % 360) as f32 / 360.0
}

pub fn initials(name: &str) -> String {
    let words: Vec<&str> = name.split_whitespace().filter(|w| w.chars().next().map(|c| c.is_alphanumeric()).unwrap_or(false)).collect();
    match words.len() {
        0 => "?".into(),
        1 => words[0].chars().take(2).collect::<String>().to_uppercase(),
        _ => words.iter().take(2).filter_map(|w| w.chars().next()).collect::<String>().to_uppercase(),
    }
}
