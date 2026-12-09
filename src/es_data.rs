use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
#[allow(dead_code)]
pub struct SystemDef {
    pub name: String,
    pub fullname: String,
    pub rom_path: PathBuf,
    pub extensions: Vec<String>,
    pub command: String,
    pub games: Vec<GameEntry>,
}

#[derive(Clone, Debug)]
#[allow(dead_code)]
pub struct GameEntry {
    pub title: String,
    pub rom_path: PathBuf,
    pub image_path: Option<PathBuf>,
    pub desc: String,
    pub genre: String,
    pub players: String,
    pub developer: String,
    pub rating: f32,
    pub favorite: bool,
    pub playcount: u32,
}

#[derive(Clone, Debug)]
struct MetaRecord {
    name: Option<String>,
    image: Option<String>,
    desc: Option<String>,
    genre: Option<String>,
    players: Option<String>,
    developer: Option<String>,
    rating: Option<f32>,
    favorite: bool,
    playcount: u32,
    hidden: bool,
}

fn home_dir() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/home/pi"))
}

pub fn expand_tilde(raw: &str, base_dir: &Path) -> PathBuf {
    let t = raw.trim();
    if let Some(rest) = t.strip_prefix("~/") {
        home_dir().join(rest)
    } else if let Some(rest) = t.strip_prefix("./") {
        base_dir.join(rest)
    } else {
        PathBuf::from(t)
    }
}

fn norm_key(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}

fn load_gamelist_meta(sys_name: &str, rom_dir: &Path) -> HashMap<String, MetaRecord> {
    let mut map = HashMap::new();
    let candidates = [
        home_dir()
            .join(".emulationstation/gamelists")
            .join(sys_name)
            .join("gamelist.xml"),
        PathBuf::from("/opt/retropie/configs/all/emulationstation/gamelists")
            .join(sys_name)
            .join("gamelist.xml"),
        rom_dir.join("gamelist.xml"),
    ];

    for gl_path in candidates {
        let Ok(xml_str) = fs::read_to_string(&gl_path) else {
            continue;
        };
        let Ok(doc) = roxmltree::Document::parse(&xml_str) else {
            continue;
        };
        for node in doc.descendants().filter(|n| n.has_tag_name("game")) {
            let Some(path_txt) = node.children().find(|c| c.has_tag_name("path")).and_then(|c| c.text()) else {
                continue;
            };
            let full = expand_tilde(path_txt, rom_dir);
            let canonical = full.canonicalize().unwrap_or(full);
            let key = norm_key(&canonical);
            let child_txt = |tag: &str| -> Option<String> {
                node.children()
                    .find(|c| c.has_tag_name(tag))
                    .and_then(|c| c.text())
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
            };
            let fav = child_txt("favorite")
                .map(|s| s.eq_ignore_ascii_case("true"))
                .unwrap_or(false);
            let hidden = child_txt("hidden")
                .map(|s| s.eq_ignore_ascii_case("true"))
                .unwrap_or(false);
            let playcount = child_txt("playcount")
                .and_then(|s| s.parse::<u32>().ok())
                .unwrap_or(0);
            let rating = child_txt("rating").and_then(|s| s.parse::<f32>().ok());
            map.insert(
                key,
                MetaRecord {
                    name: child_txt("name"),
                    image: child_txt("image"),
                    desc: child_txt("desc"),
                    genre: child_txt("genre"),
                    players: child_txt("players"),
                    developer: child_txt("developer"),
                    rating,
                    favorite: fav,
                    playcount,
                    hidden,
                },
            );
        }
    }
    map
}

fn has_matching_ext(p: &Path, exts: &[String]) -> bool {
    let fname = p
        .file_name()
        .map(|s| s.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    if fname.starts_with("._") {
        return false;
    }
    exts.iter().any(|e| fname.ends_with(e))
}

fn scan_system_games(sys_name: &str, rom_dir: &Path, exts: &[String]) -> Vec<GameEntry> {
    if !rom_dir.is_dir() {
        return Vec::new();
    }
    let meta_map = load_gamelist_meta(sys_name, rom_dir);
    let mut seen: HashSet<String> = HashSet::new();
    let mut games: Vec<GameEntry> = Vec::new();

    // Scan top-level and 1-level subdirs (mirrors EmulationStation behavior cleanly without deep junk)
    let mut dirs_to_scan = vec![(rom_dir.to_path_buf(), 0usize)];
    while let Some((dir, depth)) = dirs_to_scan.pop() {
        let Ok(rd) = fs::read_dir(&dir) else {
            continue;
        };
        for ent in rd.flatten() {
            let p = ent.path();
            if p.is_dir() {
                if depth == 0 {
                    let bname = ent.file_name().to_string_lossy().to_string();
                    if !bname.starts_with('.') {
                        dirs_to_scan.push((p, 1));
                    }
                }
                continue;
            }
            if !p.is_file() || !has_matching_ext(&p, exts) {
                continue;
            }
            let canon = p.canonicalize().unwrap_or_else(|_| p.clone());
            let key = norm_key(&canon);
            if !seen.insert(key.clone()) {
                continue;
            }
            let meta = meta_map.get(&key);
            if meta.map(|m| m.hidden).unwrap_or(false) {
                continue;
            }
            let fallback_title = p
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| "Game".into());
            let title = meta
                .and_then(|m| m.name.clone())
                .unwrap_or(fallback_title);

            let image_path = meta
                .and_then(|m| m.image.as_deref())
                .map(|raw| expand_tilde(raw, rom_dir))
                .filter(|ip| ip.is_file())
                .or_else(|| {
                    // Also check RetroPie default downloaded_images/<sys>/<stem>-image.png
                    let stem = p.file_stem()?.to_string_lossy();
                    let cand_png = home_dir()
                        .join(".emulationstation/downloaded_images")
                        .join(sys_name)
                        .join(format!("{}-image.png", stem));
                    if cand_png.is_file() {
                        Some(cand_png)
                    } else {
                        let cand_jpg = cand_png.with_extension("jpg");
                        if cand_jpg.is_file() { Some(cand_jpg) } else { None }
                    }
                });

            games.push(GameEntry {
                title,
                rom_path: p,
                image_path,
                desc: meta.and_then(|m| m.desc.clone()).unwrap_or_default(),
                genre: meta.and_then(|m| m.genre.clone()).unwrap_or_default(),
                players: meta.and_then(|m| m.players.clone()).unwrap_or_default(),
                developer: meta.and_then(|m| m.developer.clone()).unwrap_or_default(),
                rating: meta.and_then(|m| m.rating).unwrap_or(0.0),
                favorite: meta.map(|m| m.favorite).unwrap_or(false),
                playcount: meta.map(|m| m.playcount).unwrap_or(0),
            });
        }
    }

    games.sort_by(|a, b| {
        b.favorite
            .cmp(&a.favorite)
            .then_with(|| a.title.to_ascii_lowercase().cmp(&b.title.to_ascii_lowercase()))
    });
    games
}

pub fn load_retropie_systems() -> Vec<SystemDef> {
    let cfg_candidates = [
        home_dir().join(".emulationstation/es_systems.cfg"),
        PathBuf::from("/etc/emulationstation/es_systems.cfg"),
    ];
    let Some(cfg_path) = cfg_candidates.into_iter().find(|p| p.is_file()) else {
        return Vec::new();
    };
    let Ok(xml_str) = fs::read_to_string(&cfg_path) else {
        return Vec::new();
    };
    let Ok(doc) = roxmltree::Document::parse(&xml_str) else {
        return Vec::new();
    };

    let mut systems = Vec::new();
    for s in doc.descendants().filter(|n| n.has_tag_name("system")) {
        let tag = |t: &str| -> String {
            s.children()
                .find(|c| c.has_tag_name(t))
                .and_then(|c| c.text())
                .map(|x| x.trim().to_string())
                .unwrap_or_default()
        };
        let name = tag("name");
        let fullname = tag("fullname");
        let path_raw = tag("path");
        let ext_raw = tag("extension");
        let command = tag("command");
        if name.is_empty() || path_raw.is_empty() || command.is_empty() {
            continue;
        }
        let rom_path = expand_tilde(&path_raw, &home_dir());
        let exts: Vec<String> = ext_raw
            .split_whitespace()
            .map(|e| e.to_ascii_lowercase())
            .collect();
        let games = scan_system_games(&name, &rom_path, &exts);
        if games.is_empty() {
            continue;
        }
        systems.push(SystemDef {
            name,
            fullname: if fullname.is_empty() { "System".into() } else { fullname },
            rom_path,
            extensions: exts,
            command,
            games,
        });
    }

    // Put active game consoles + ports first cleanly, retropie setup menu last
    systems.sort_by(|a, b| {
        let a_rp = a.name == "retropie";
        let b_rp = b.name == "retropie";
        a_rp.cmp(&b_rp).then_with(|| a.name.cmp(&b.name))
    });
    systems
}

pub fn build_launch_command(sys: &SystemDef, game: &GameEntry) -> String {
    let rom_abs = game
        .rom_path
        .canonicalize()
        .unwrap_or_else(|_| game.rom_path.clone());
    let rom_quoted = format!("'{}'", rom_abs.to_string_lossy().replace('\'', "'\"'\"'"));
    sys.command.replace("%ROM%", &rom_quoted)
}

/// Persists favorite toggle cleanly in ES gamelist.xml so ES & Comic Launcher stay in sync.
pub fn toggle_favorite_in_gamelist(sys: &SystemDef, game: &mut GameEntry) {
    game.favorite = !game.favorite;
    let gl_path = home_dir()
        .join(".emulationstation/gamelists")
        .join(&sys.name)
        .join("gamelist.xml");
    if let Some(parent) = gl_path.parent() {
        let _ = fs::create_dir_all(parent);
    }

    let rel_rom = if let Ok(r) = game.rom_path.strip_prefix(&sys.rom_path) {
        format!("./{}", r.to_string_lossy().replace('\\', "/"))
    } else {
        game.rom_path.to_string_lossy().replace('\\', "/")
    };

    let existing = fs::read_to_string(&gl_path).unwrap_or_else(|_| "<gameList>\n</gameList>\n".into());
    // Lightweight safe update preserving existing entries
    let esc_title = game
        .title
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    let esc_path = rel_rom
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");

    if let Some(pos_path) = existing.find(&esc_path) {
        if let Some(end_game) = existing[pos_path..].find("</game>") {
            let block_end = pos_path + end_game;
            let block = &existing[pos_path..block_end];
            let fav_val = if game.favorite { "true" } else { "false" };
            let updated_block = if let Some(f0) = block.find("<favorite>") {
                if let Some(f1) = block[f0..].find("</favorite>") {
                    format!("{}<favorite>{}{}", &block[..f0], fav_val, &block[f0 + f1..])
                } else {
                    block.to_string()
                }
            } else {
                format!("{}\t<favorite>{}</favorite>\n\t", block, fav_val)
            };
            let new_xml = format!("{}{}{}", &existing[..pos_path], updated_block, &existing[block_end..]);
            let _ = fs::write(&gl_path, new_xml);
            return;
        }
    }

    if let Some(close_pos) = existing.rfind("</gameList>") {
        let entry = format!(
            "\t<game>\n\t\t<path>{}</path>\n\t\t<name>{}</name>\n\t\t<favorite>{}</favorite>\n\t</game>\n",
            esc_path,
            esc_title,
            if game.favorite { "true" } else { "false" }
        );
        let new_xml = format!("{}{}{}", &existing[..close_pos], entry, &existing[close_pos..]);
        let _ = fs::write(&gl_path, new_xml);
    }
}
