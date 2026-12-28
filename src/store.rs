use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

pub const SPEEDS: [f64; 4] = [0.75, 1., 1.25, 1.5];
pub const REPEATS: [i32; 5] = [0, 1, 2, 4, -1];
pub const SLEEP: [i32; 5] = [0, 15, 30, 60, -1];
pub const PAGE: u16 = 10;
pub const QUL_YASSER: &str = "qul:yasser-al-dosari";
const OLD_YASSER: &str = "ea:Yasser_Ad-Dussary_128kbps";

fn migrate_reciter(reciter: &mut String) {
    if reciter == OLD_YASSER {
        *reciter = QUL_YASSER.into();
    }
}
pub type Verse = [u16; 2];

/// Translations that can be read aloud after each ayah: label and audio edition.
pub const SPOKEN: [(&str, &str); 3] = [
    ("Off", ""),
    ("Urdu", "aq:ur.khan"),
    ("English", "aq:en.walk"),
];
/// Recordings that are cut off partway at every source, so they are never played.
pub const INCOMPLETE: [(&str, Verse); 1] = [("aq:ur.khan", [60, 10])];
#[derive(Deserialize, Serialize)]
#[serde(default)]
pub struct Settings {
    pub arabic_size: usize,
    pub spacing: usize,
    pub show_translation: bool,
    pub translations: Vec<String>,
    pub reciter: String,
    pub fav_reciters: Vec<String>,
    pub volume: f64,
    pub speed: usize,
    pub repeat: usize,
    pub continuous: bool,
    pub auto_next_surah: bool,
    pub basmala_audio: bool,
    pub spoken: String,
    pub follow: bool,
    pub cache: bool,
    pub arabic_font: String,
    pub notch: bool,
    pub taskbar: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            arabic_size: 1,
            spacing: 1,
            show_translation: true,
            translations: vec!["en.sahih".into()],
            reciter: "aq:ar.alafasy".into(),
            fav_reciters: vec![],
            volume: 0.8,
            speed: 1,
            repeat: 0,
            continuous: true,
            auto_next_surah: true,
            basmala_audio: true,
            spoken: String::new(),
            follow: true,
            cache: true,
            arabic_font: "auto".into(),
            notch: true,
            taskbar: true,
        }
    }
}
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Bookmark {
    pub note: String,
    pub t: f64,
}
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Session {
    pub s: u16,
    pub a: u16,
    pub reciter: String,
    pub t: f64,
}
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Activity {
    pub s: u16,
    pub a: u16,
    pub t: f64,
    pub kind: String,
    pub reciter: Option<String>,
}
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Library {
    pub bookmarks: BTreeMap<String, Bookmark>,
    pub fav_surahs: Vec<u16>,
    pub last_read: Option<Verse>,
    pub session: Option<Session>,
    pub recent_read: Vec<Activity>,
    pub recent_played: Vec<Activity>,
    pub history: Vec<Activity>,
}
pub struct Store {
    pub settings: Settings,
    pub library: Library,
    pub dir: Option<PathBuf>,
}

pub fn valid([s, a]: Verse) -> bool {
    (1..=114).contains(&s) && (1..=286).contains(&a)
}
pub fn reference(value: &str) -> Option<Verse> {
    let (s, a) = value.split_once(':')?;
    let pair = [s.parse().ok()?, a.parse().ok()?];
    valid(pair).then_some(pair)
}
fn now() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs_f64()
}
fn load<T: Default + Serialize + DeserializeOwned>(dir: Option<&Path>, name: &str) -> T {
    let Some(path) = dir.map(|d| d.join(name)) else {
        return T::default();
    };
    let Some(raw) = fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
    else {
        return T::default();
    };
    if let Ok(full) = serde_json::from_value(raw.clone()) {
        return full;
    }
    // Keep independently valid fields if an older or hand-edited file contains
    // one malformed value.
    let Ok(mut fallback) = serde_json::to_value(T::default()) else {
        return T::default();
    };
    let Some(fields) = raw.as_object() else {
        return T::default();
    };
    for (name, value) in fields {
        if fallback.get(name).is_none() {
            continue;
        }
        let old = std::mem::replace(&mut fallback[name], value.clone());
        if serde_json::from_value::<T>(fallback.clone()).is_err() {
            fallback[name] = old;
        }
    }
    serde_json::from_value(fallback).unwrap_or_default()
}
fn save(dir: Option<&Path>, name: &str, value: &impl Serialize) {
    let Some(dir) = dir else {
        return;
    };
    let target = dir.join(name);
    let temp = target.with_extension("json.tmp");
    let result = (|| -> std::io::Result<()> {
        fs::create_dir_all(dir)?;
        fs::write(&temp, serde_json::to_vec_pretty(value)?)?;
        fs::rename(temp, target)
    })();
    if let Err(error) = result {
        eprintln!("Could not save Quran {name}: {error}");
    }
}
fn entry_value(s: u16, a: u16, t: f64, reciter: Option<&str>) -> Activity {
    Activity {
        s,
        a,
        t,
        kind: if reciter.is_none() { "read" } else { "play" }.into(),
        reciter: reciter.map(str::to_owned),
    }
}
impl Store {
    pub fn new(dir: Option<PathBuf>) -> Self {
        let mut settings: Settings = load(dir.as_deref(), "settings.json");
        settings.arabic_size = settings.arabic_size.min(3);
        settings.spacing = settings.spacing.min(2);
        settings.speed = settings.speed.min(SPEEDS.len() - 1);
        settings.repeat = settings.repeat.min(REPEATS.len() - 1);
        settings.volume = settings.volume.clamp(0., 1.);
        if !SPOKEN.iter().any(|(_, id)| *id == settings.spoken) {
            settings.spoken.clear();
        }
        settings
            .translations
            .retain(|e| !e.is_empty() && e.len() < 60);
        settings.translations.truncate(4);
        migrate_reciter(&mut settings.reciter);
        for reciter in &mut settings.fav_reciters {
            migrate_reciter(reciter);
        }
        if let Some(first) = settings.fav_reciters.iter().position(|id| id == QUL_YASSER) {
            let mut index = 0;
            settings.fav_reciters.retain(|id| {
                let keep = id != QUL_YASSER || index == first;
                index += 1;
                keep
            });
        }
        if !settings
            .reciter
            .split_once(':')
            .is_some_and(|(tag, id)| matches!(tag, "aq" | "qc" | "ea" | "qul") && !id.is_empty())
        {
            settings.reciter = Settings::default().reciter;
        }
        let mut library: Library = load(dir.as_deref(), "library.json");
        library.bookmarks.retain(|key, _| reference(key).is_some());
        library.last_read = library.last_read.filter(|r| valid(*r));
        library.session = library.session.filter(|s| valid([s.s, s.a]));
        if let Some(session) = &mut library.session {
            migrate_reciter(&mut session.reciter);
        }
        library.fav_surahs.retain(|s| (1..=114).contains(s));
        library.fav_surahs.sort_unstable();
        library.fav_surahs.dedup();
        for list in [
            &mut library.recent_read,
            &mut library.recent_played,
            &mut library.history,
        ] {
            list.retain(|a| valid([a.s, a.a]));
            for entry in list {
                if let Some(reciter) = &mut entry.reciter {
                    migrate_reciter(reciter);
                }
            }
        }
        Self {
            settings,
            library,
            dir,
        }
    }
    pub fn save_settings(&self) {
        save(self.dir.as_deref(), "settings.json", &self.settings);
    }
    pub fn save_library(&self) {
        save(self.dir.as_deref(), "library.json", &self.library);
    }
    pub fn bookmark(&self, s: u16, a: u16) -> Option<&Bookmark> {
        self.library.bookmarks.get(&format!("{s}:{a}"))
    }
    pub fn toggle_bookmark(&mut self, s: u16, a: u16) {
        let key = format!("{s}:{a}");
        if self.library.bookmarks.remove(&key).is_none() {
            self.library.bookmarks.insert(
                key,
                Bookmark {
                    note: String::new(),
                    t: now(),
                },
            );
        }
        self.save_library();
    }
    pub fn note(&mut self, s: u16, a: u16, text: &str) {
        let entry = self
            .library
            .bookmarks
            .entry(format!("{s}:{a}"))
            .or_insert_with(|| Bookmark {
                note: String::new(),
                t: now(),
            });
        entry.note = text.trim().chars().take(2000).collect();
        self.save_library();
    }
    pub fn mark(&mut self, s: u16, a: u16, reciter: Option<&str>) {
        let t = now();
        let entry = entry_value(s, a, t, reciter);
        let recent = if let Some(reciter) = reciter {
            self.library.session = Some(Session {
                s,
                a,
                reciter: reciter.into(),
                t,
            });
            &mut self.library.recent_played
        } else {
            self.library.last_read = Some([s, a]);
            &mut self.library.recent_read
        };
        recent.retain(|item| item.s != s);
        recent.insert(0, entry.clone());
        recent.truncate(12);
        let history = &mut self.library.history;
        if let Some(last) = history
            .first_mut()
            .filter(|last| last.s == s && last.kind == entry.kind)
        {
            *last = entry;
        } else {
            history.insert(0, entry);
            history.truncate(40);
        }
        self.save_library();
    }
    pub fn clear_history(&mut self) {
        self.library.history.clear();
        self.library.recent_read.clear();
        self.library.recent_played.clear();
        self.save_library();
    }
    pub fn opened_folder(&self) -> Option<Value> {
        self.dir
            .as_ref()
            .map(|dir| json!({"type":"open","target":dir.to_string_lossy()}))
    }
}
