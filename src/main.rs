#![windows_subsystem = "windows"]

mod api;
mod audio;
mod font;
mod http;
mod store;
mod views;

use api::{Api, Request, numeral, rows, str_at};
use audio::{Command as Audio, Status as AudioStatus};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    env,
    hash::{DefaultHasher, Hash, Hasher},
    io::{self, BufRead, Write},
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::Ordering,
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
    },
    thread,
    time::{Duration, Instant},
};
use store::{PAGE, REPEATS, SLEEP, SPEEDS, Store, Verse, valid};

#[derive(Default, Deserialize)]
#[serde(default)]
struct Input {
    #[serde(rename = "type")]
    ty: String,
    id: String,
    kind: String,
    value: Value,
    target: String,
    width: f64,
    height: f64,
    dark: Option<bool>,
    accent: Option<String>,
    theme: Value,
    taskbar: Option<bool>,
    on: Option<bool>,
}
enum Message {
    Host(Input),
    Data(Request, Result<Value, String>),
    Audio(audio::Event),
    Button(audio::Button),
    Eof,
}
#[derive(Clone, Copy, Eq, PartialEq)]
enum Screen {
    Home,
    Read,
    Listen,
    Search,
    Bookmarks,
    Reciters,
    Translations,
    History,
    Settings,
    Note,
}
impl Screen {
    fn parse(id: &str) -> Option<Self> {
        Some(match id {
            "home" => Self::Home,
            "read" => Self::Read,
            "listen" => Self::Listen,
            "search" => Self::Search,
            "bookmarks" => Self::Bookmarks,
            "reciters" => Self::Reciters,
            "translations" => Self::Translations,
            "history" => Self::History,
            "settings" => Self::Settings,
            "note" => Self::Note,
            _ => return None,
        })
    }
    fn key(self) -> &'static str {
        match self {
            Self::Home => "home",
            Self::Read => "read",
            Self::Listen => "listen",
            Self::Search => "search",
            Self::Bookmarks => "bookmarks",
            Self::Reciters => "reciters",
            Self::Translations => "translations",
            Self::History => "history",
            Self::Settings => "settings",
            Self::Note => "note",
        }
    }
}
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Playback {
    #[default]
    Idle,
    Loading,
    Playing,
    Paused,
    Error,
}
impl Playback {
    fn live(self) -> bool {
        matches!(self, Self::Playing | Self::Loading | Self::Paused)
    }
}
#[derive(Default)]
struct Player {
    verse: Option<Verse>,
    reciter: String,
    state: Playback,
    token: u64,
    position: u64,
    length: u64,
    basmala: bool,
    /// The spoken translation of the ayah is playing, not its recitation.
    translating: bool,
    repeats: i32,
    range: Option<Verse>,
    range_surah: u16,
    loop_range: bool,
    error: Option<String>,
    pending: bool,
}
impl Player {
    fn progress(&self) -> f64 {
        if self.length == 0 {
            0.
        } else {
            (self.position as f64 / self.length as f64).min(1.)
        }
    }
}

const NO_TRANSLATION: &str = "The spoken translation of this ayah could not be loaded. Nothing was skipped.";
const CUT_TRANSLATION: &str = "The recording of this ayah's translation is cut off at its source, so it was not played. Press Next to go on.";
/// Whether a file named by its ayah's number in the whole Quran is ayah `number`.
fn is_ayah_file(url: &str, number: u16) -> bool {
    url.rsplit('/')
        .next()
        .and_then(|name| name.strip_suffix(".mp3"))
        .is_some_and(|name| name.parse() == Ok(number))
}

struct App {
    store: Store,
    api: Arc<Api>,
    fonts: RefCell<font::Arabic>,
    client: Sender<Request>,
    sender: Sender<Message>,
    values: HashMap<Request, Value>,
    errors: HashMap<Request, String>,
    pending: HashSet<Request>,
    screen: Screen,
    trail: Vec<Screen>,
    reader: Verse,
    player: Player,
    audio: Option<Sender<Audio>>,
    home_query: String,
    reciter_query: String,
    query: String,
    search: Option<Request>,
    note_at: Verse,
    note: String,
    listen_more: bool,
    followed: Option<Verse>,
    jump_gen: u64,
    sleep: usize,
    sleep_at: Option<Instant>,
    last_audio_draw: Instant,
    now_playing: Option<audio::NowPlaying>,
    page_open: bool,
    taskbar: bool,
    preview: bool,
    popup: bool,
    width: f64,
    height: f64,
    dark: bool,
    accent: String,
    sent: HashMap<&'static str, u64>,
    show_once: bool,
    last_use: Instant,
    trimmed: bool,
}

impl App {
    fn new(sender: Sender<Message>) -> Self {
        let store = Store::new(env::var_os("FENN_DATA_DIR").map(PathBuf::from));
        let api = Arc::new(Api::new(store.dir.clone(), store.settings.cache));
        let (client, requests) = mpsc::channel::<Request>();
        let requests = Arc::new(Mutex::new(requests));
        for _ in 0..3 {
            let (requests, api, sender) = (requests.clone(), api.clone(), sender.clone());
            thread::spawn(move || {
                loop {
                    let task = match requests.lock() {
                        Ok(inbox) => inbox.recv(),
                        Err(_) => return,
                    };
                    let Ok(task) = task else {
                        return;
                    };
                    let result = api.load(&task);
                    if sender.send(Message::Data(task, result)).is_err() {
                        return;
                    }
                }
            });
        }
        let reader = store.library.last_read.unwrap_or([1, 1]);
        let player = Player {
            reciter: store.settings.reciter.clone(),
            ..Default::default()
        };
        let now = Instant::now();
        Self {
            store,
            api,
            fonts: RefCell::new(font::Arabic::new()),
            client,
            sender,
            values: HashMap::new(),
            errors: HashMap::new(),
            pending: HashSet::new(),
            screen: Screen::Home,
            trail: Vec::new(),
            reader,
            player,
            audio: None,
            home_query: String::new(),
            reciter_query: String::new(),
            query: String::new(),
            search: None,
            note_at: [1, 1],
            note: String::new(),
            listen_more: false,
            followed: None,
            jump_gen: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs(),
            sleep: 0,
            sleep_at: None,
            last_audio_draw: now,
            now_playing: None,
            page_open: false,
            taskbar: false,
            preview: false,
            popup: false,
            width: 104.,
            height: 36.,
            dark: env::var("FENN_THEME").as_deref() != Ok("light"),
            accent: env::var("FENN_ACCENT").unwrap_or_else(|_| "#7C5CFF".into()),
            sent: HashMap::new(),
            show_once: false,
            last_use: now,
            trimmed: false,
        }
    }
    fn request(&mut self, key: Request) {
        if !self.values.contains_key(&key)
            && !self.errors.contains_key(&key)
            && self.pending.insert(key.clone())
        {
            let _ = self.client.send(key);
        }
    }
    fn ensure_reader(&mut self, s: u16) {
        self.request(Request::Text(s));
        if self.store.settings.show_translation {
            for edition in self.store.settings.translations.clone() {
                self.request(Request::Translation(s, edition));
            }
        }
    }
    fn refresh_translations(&mut self) {
        self.ensure_reader(self.reader[0]);
        if let Some([s, _]) = self.player.verse
            && s != self.reader[0]
        {
            self.ensure_reader(s);
        }
    }
    fn ensure_page(&mut self) {
        self.request(Request::Surahs);
        self.request(Request::Text(1));
        if self.store.library.session.is_some() {
            self.request(Request::Reciters);
        }
        match self.screen {
            Screen::Read => {
                self.ensure_reader(self.reader[0]);
                if self.store.settings.show_translation {
                    self.request(Request::Editions);
                }
            }
            Screen::Listen => {
                self.ensure_reader(self.player.verse.unwrap_or(self.reader)[0]);
                self.request(Request::Reciters);
            }
            Screen::Reciters => self.request(Request::Reciters),
            Screen::Translations => self.request(Request::Editions),
            Screen::Settings => {
                self.request(Request::Editions);
                self.request(Request::Reciters);
            }
            _ => {}
        }
    }
    fn data(&self, request: &Request) -> Option<&Value> {
        self.values.get(request)
    }
    fn surah(&self, s: u16) -> Option<&Value> {
        self.data(&Request::Surahs)?
            .as_array()?
            .get(usize::from(s.checked_sub(1)?))
    }
    fn name(&self, s: u16) -> String {
        self.surah(s)
            .map(|v| str_at(v, "en"))
            .filter(|s| !s.is_empty())
            .map_or_else(|| format!("Surah {s}"), str::to_owned)
    }
    fn count(&self, s: u16) -> u16 {
        let metadata = self
            .surah(s)
            .map(|meta| numeral(&meta["ayahs"]) as u16)
            .unwrap_or(0);
        if metadata > 0 {
            metadata
        } else {
            self.values
                .get(&Request::Text(s))
                .map(|v| rows(&v["ayahs"]).len() as u16)
                .unwrap_or(0)
        }
    }
    fn navigate(&mut self, screen: Screen) {
        if self.screen != screen {
            self.trail.push(self.screen);
            if self.trail.len() > 32 {
                self.trail.remove(0);
            }
            self.screen = screen;
        }
        self.ensure_page();
    }
    fn back(&mut self) {
        self.screen = self.trail.pop().unwrap_or(Screen::Home);
        self.ensure_page();
    }
    fn open_verse(&mut self, [s, a]: Verse) {
        if !valid([s, a]) {
            return;
        }
        self.reader = [
            s,
            if self.count(s) > 0 {
                a.min(self.count(s))
            } else {
                a
            },
        ];
        self.store.mark(self.reader[0], self.reader[1], None);
        self.navigate(Screen::Read);
        self.prune();
    }
    fn prune(&mut self) {
        let reader = self.reader[0];
        let playing = self.player.verse.map(|p| p[0]);
        let edition = &self.store.settings.translations;
        let current_reciter = &self.player.reciter;
        let spoken = &self.store.settings.spoken;
        let search = self.search.as_ref();
        self.values.retain(|key, _| match key {
            Request::Text(s) => *s == 1 || *s == reader || Some(*s) == playing,
            Request::Translation(s, e) => {
                (*s == reader || Some(*s) == playing) && edition.contains(e)
            }
            Request::Audio(s, r) => {
                (r == current_reciter || r == spoken) && (*s == 1 || Some(*s) == playing)
            }
            Request::Search(_, _) => Some(key) == search,
            _ => true,
        });
        self.errors.retain(|key, _| match key {
            Request::Text(s) => *s == 1 || *s == reader || Some(*s) == playing,
            Request::Translation(s, e) => {
                (*s == reader || Some(*s) == playing) && edition.contains(e)
            }
            Request::Audio(s, r) => {
                (r == current_reciter || r == spoken) && (*s == 1 || Some(*s) == playing)
            }
            Request::Search(_, _) => Some(key) == search,
            _ => true,
        });
    }
    fn command(&self, action: Audio) {
        if let Some(engine) = &self.audio {
            let _ = engine.send(action);
        }
    }
    fn prepare_audio(&mut self) {
        if self.audio.is_none() {
            let sender = self.sender.clone();
            let presses = self.sender.clone();
            let engine = audio::start(
                move |event| {
                    let _ = sender.send(Message::Audio(event));
                },
                move |button| {
                    let _ = presses.send(Message::Button(button));
                },
            );
            self.audio = Some(engine);
            self.command(Audio::Volume(self.store.settings.volume));
            self.command(Audio::Speed(SPEEDS[self.store.settings.speed]));
        }
    }
    fn play(&mut self, [s, a]: Verse, allow_basmala: bool, forced: bool) {
        if !valid([s, a]) {
            return;
        }
        self.command(Audio::Stop);
        let a = if self.count(s) > 0 {
            a.min(self.count(s))
        } else {
            a
        };
        self.player.verse = Some([s, a]);
        self.player.reciter = self.store.settings.reciter.clone();
        self.player.repeats = REPEATS[self.store.settings.repeat].max(0);
        self.player.basmala =
            allow_basmala && a == 1 && !matches!(s, 1 | 9) && self.store.settings.basmala_audio;
        self.player.translating = false;
        if let Some(voice) = self.voice() {
            self.errors.remove(&Request::Audio(s, voice));
        }
        self.scope_range(s);
        if self.player.range.is_some_and(|[lo, hi]| a < lo || a > hi) {
            self.player.loop_range = false;
        }
        self.ensure_reader(s);
        self.request(Request::Reciters);
        self.prune();
        self.follow(forced);
        self.queue_play(0);
    }
    /// A range only means something in the surah it was set for.
    fn scope_range(&mut self, s: u16) {
        if self.player.range_surah != s {
            self.player.range_surah = s;
            self.player.range = None;
            self.player.loop_range = false;
        }
    }
    fn queue_play(&mut self, offset: u64) {
        self.player.token = self.player.token.wrapping_add(1);
        self.player.position = offset;
        self.player.length = 0;
        self.player.error = None;
        self.player.state = Playback::Loading;
        self.player.pending = true;
        self.resume_pending();
    }
    /// Who reads the translation aloud after each ayah, if anyone.
    fn voice(&self) -> Option<String> {
        let id = &self.store.settings.spoken;
        (!id.is_empty() && *id != self.player.reciter).then(|| id.clone())
    }
    /// The translation follows the last repeat of an ayah.
    fn translation_next(&self) -> bool {
        !self.player.basmala
            && !self.player.translating
            && self.player.repeats <= 0
            && self.voice().is_some()
    }
    fn incomplete(&self, s: u16, a: u16) -> bool {
        self.voice()
            .is_some_and(|voice| store::INCOMPLETE.contains(&(voice.as_str(), [s, a])))
    }
    /// The spoken translation of exactly this ayah. An address that cannot be shown to
    /// belong to it is never played.
    fn voice_urls(&self, s: u16, a: u16) -> Option<Vec<String>> {
        let voice = self.voice()?;
        if self.incomplete(s, a) {
            return None;
        }
        let list = self.values.get(&Request::Audio(s, voice.clone()))?;
        if self.count(s) == 0 || rows(list).len() != usize::from(self.count(s)) {
            return None;
        }
        let number = (1..s).map(|s| self.count(s)).sum::<u16>() + a;
        let mut urls = self.audio_urls(s, a, &voice)?;
        urls.retain(|url| is_ayah_file(url, number));
        if voice == "aq:ur.khan" {
            // The same recording from a second host.
            urls.push(format!(
                "https://everyayah.com/data/translations/urdu_shamshad_ali_khan_46kbps/{s:03}{a:03}.mp3"
            ));
        }
        Some(urls)
    }
    fn audio_urls(&self, s: u16, a: u16, reciter: &str) -> Option<Vec<String>> {
        let list = self.values.get(&Request::Audio(s, reciter.to_owned()))?;
        let urls = rows(list).get(usize::from(a.checked_sub(1)?))?;
        Some(
            rows(urls)
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect(),
        )
    }
    fn resume_pending(&mut self) {
        if !self.player.pending {
            return;
        }
        let Some([s, a]) = self.player.verse else {
            return;
        };
        for chapter in [Some(s), self.player.basmala.then_some(1)]
            .into_iter()
            .flatten()
        {
            let key = Request::Audio(chapter, self.player.reciter.clone());
            if let Some(problem) = self.errors.get(&key) {
                self.player.pending = false;
                self.player.state = Playback::Error;
                self.player.error = Some(problem.clone());
                return;
            }
            if !self.values.contains_key(&key) {
                self.request(key);
                return;
            }
        }
        let voice = self.voice();
        if let Some(voice) = &voice {
            // The surah list tells which file belongs to which ayah.
            for key in [Request::Surahs, Request::Audio(s, voice.clone())] {
                if !self.values.contains_key(&key) && !self.errors.contains_key(&key) {
                    self.request(key);
                    return;
                }
            }
        }
        let reciter = &self.player.reciter;
        let target = if self.player.basmala { [1, 1] } else { [s, a] };
        let urls = if self.player.translating {
            self.voice_urls(s, a)
        } else {
            self.audio_urls(target[0], target[1], reciter)
        };
        let Some(urls) = urls.filter(|urls| !urls.is_empty()) else {
            self.player.pending = false;
            self.player.state = Playback::Error;
            self.player.error = Some(
                if self.player.translating && self.incomplete(s, a) {
                    CUT_TRANSLATION
                } else if self.player.translating {
                    NO_TRANSLATION
                } else {
                    "This reciter’s audio for this ayah is unavailable."
                }
                .into(),
            );
            return;
        };
        let next = if self.translation_next() {
            self.voice_urls(s, a)
        } else {
            self.next_verse()
                .and_then(|[s, a]| self.audio_urls(s, a, reciter))
        }
        .unwrap_or_default();
        self.prepare_audio();
        self.player.pending = false;
        self.command(Audio::Play {
            token: self.player.token,
            urls,
            next,
            offset: self.player.position,
        });
    }
    fn next_verse(&self) -> Option<Verse> {
        let [s, a] = self.player.verse?;
        if self.player.basmala || REPEATS[self.store.settings.repeat] < 0 || self.player.repeats > 0
        {
            return Some([s, a]);
        }
        if self.player.loop_range
            && let Some([from, to]) = self.player.range
            && a >= to
        {
            return Some([s, from]);
        }
        if !self.store.settings.continuous {
            return None;
        }
        if a < self.count(s) {
            return Some([s, a + 1]);
        }
        if self.sleep != 4 && self.store.settings.auto_next_surah && s < 114 {
            return Some([s + 1, 1]);
        }
        None
    }
    fn advance(&mut self) {
        let Some(current) = self.player.verse else {
            return;
        };
        if self.translation_next() {
            self.player.translating = true;
            self.queue_play(0);
            return;
        }
        self.player.translating = false;
        let Some(next) = self.next_verse() else {
            if self.sleep == 4 && current[1] >= self.count(current[0]) {
                self.sleep = 0;
                self.halt();
                self.player.error = Some("Sleep timer: stopped at the end of the surah.".into());
            } else {
                self.halt();
            }
            return;
        };
        if self.player.basmala {
            self.player.basmala = false;
        } else if self.player.repeats > 0 {
            self.player.repeats -= 1;
        } else if next != current || self.player.loop_range {
            self.player.repeats = REPEATS[self.store.settings.repeat].max(0);
        }
        if next[0] != current[0] {
            self.play(next, true, false);
        } else {
            self.player.verse = Some(next);
            self.follow(false);
            self.queue_play(0);
        }
    }
    fn follow(&mut self, forced: bool) {
        let Some([s, a]) = self.player.verse else {
            return;
        };
        let old = self.followed.replace([s, a]);
        if !self.store.settings.follow {
            return;
        }
        if !forced
            && !old.is_some_and(|[prev_s, prev_a]| {
                self.reader[0] == prev_s
                    && self.reader[1] <= prev_a
                    && prev_a < self.reader[1] + PAGE
            })
        {
            return;
        }
        if self.reader[0] != s && forced && self.screen != Screen::Read {
            return;
        }
        self.reader = [s, a];
        self.ensure_reader(s);
    }
    fn halt(&mut self) {
        self.command(Audio::Stop);
        self.player.token = self.player.token.wrapping_add(1);
        self.player.state = Playback::Idle;
        self.player.position = 0;
        self.player.length = 0;
        self.player.pending = false;
        self.player.basmala = false;
        self.player.translating = false;
        self.player.error = None;
    }
    fn toggle_play(&mut self) {
        match self.player.state {
            Playback::Playing => self.command(Audio::Pause),
            Playback::Loading => self.halt(),
            Playback::Paused => self.command(Audio::Resume),
            Playback::Error => self.retry(),
            Playback::Idle => {
                if let Some(verse) = self.player.verse {
                    self.play(verse, false, true);
                } else if let Some(session) = self.store.library.session.clone() {
                    self.play([session.s, session.a], false, true);
                } else {
                    self.play(self.reader, true, true);
                }
            }
        }
    }
    fn press(&mut self, button: audio::Button) -> bool {
        use audio::Button;
        let playing = matches!(self.player.state, Playback::Playing | Playback::Loading);
        match button {
            Button::Play if !playing => self.toggle_play(),
            Button::Pause if playing => self.toggle_play(),
            Button::Stop => self.halt(),
            Button::Next => self.step(1),
            Button::Previous => self.step(-1),
            Button::Play | Button::Pause => return false,
        }
        true
    }
    /// Keeps Windows' media controls on the ayah being recited.
    fn show_media(&mut self) {
        if self.audio.is_none() || self.player.state == Playback::Loading {
            return;
        }
        let Some(now) = self.media() else {
            return;
        };
        if self.now_playing.as_ref() != Some(&now) {
            self.command(Audio::Show(now.clone()));
            self.now_playing = Some(now);
        }
    }
    fn retry(&mut self) {
        if let Some([s, _]) = self.player.verse {
            self.errors
                .remove(&Request::Audio(s, self.player.reciter.clone()));
            self.errors
                .remove(&Request::Audio(1, self.player.reciter.clone()));
            if let Some(voice) = self.voice() {
                self.errors.remove(&Request::Surahs);
                self.errors.remove(&Request::Audio(s, voice));
            }
            self.queue_play(self.player.position);
        }
    }
    fn step(&mut self, delta: i32) {
        let Some([mut s, a]) = self.player.verse else {
            self.play(self.reader, true, true);
            return;
        };
        let mut next = i32::from(a) + delta;
        if self.player.basmala && delta > 0 {
            next = i32::from(a);
        }
        let total = i32::from(self.count(s).max(1));
        if next < 1 && s > 1 {
            s -= 1;
            next = i32::from(self.count(s).max(1));
        } else if next > total && s < 114 {
            s += 1;
            next = 1;
        } else {
            next = next.clamp(1, total);
        }
        self.play([s, next as u16], false, true);
    }
    fn on_audio(&mut self, event: audio::Event) -> bool {
        if event.token != self.player.token {
            return false;
        }
        self.player.position = event.position;
        self.player.length = event.length;
        match event.status {
            AudioStatus::Playing => {
                let starting = self.player.state == Playback::Loading;
                self.player.state = Playback::Playing;
                if starting
                    && !self.player.basmala
                    && !self.player.translating
                    && let Some([s, a]) = self.player.verse
                {
                    self.store.mark(s, a, Some(&self.player.reciter));
                }
            }
            AudioStatus::Paused => self.player.state = Playback::Paused,
            AudioStatus::Progress => {
                if self.last_audio_draw.elapsed() < Duration::from_millis(850) {
                    return false;
                }
                self.last_audio_draw = Instant::now();
            }
            AudioStatus::Ended => self.advance(),
            AudioStatus::Error => {
                self.player.state = Playback::Error;
                self.player.error = Some(if self.player.translating {
                    NO_TRANSLATION.into()
                } else {
                    event.message
                });
            }
        }
        true
    }
    fn complete(&mut self, key: Request, result: Result<Value, String>) -> bool {
        self.pending.remove(&key);
        if matches!(key, Request::Search(..)) && self.search.as_ref() != Some(&key) {
            return false;
        }
        match result {
            Ok(value) => {
                self.values.insert(key, value);
            }
            Err(error) => {
                self.errors.insert(key, error);
            }
        }
        self.prune();
        self.resume_pending();
        true
    }
    fn parse_verse(&self, value: &str) -> Option<Verse> {
        let clean = value.trim().replace([':', '.'], " ");
        let mut fields = clean.split_whitespace();
        let s = fields.next()?.parse::<u16>().ok()?;
        let a = match fields.next() {
            Some(digits) => digits.parse::<u16>().ok()?,
            None => 1,
        };
        if fields.next().is_some() || !valid([s, a]) || self.count(s) > 0 && a > self.count(s) {
            return None;
        }
        Some([s, a])
    }
    fn search(&mut self, from_home: bool, force: bool) {
        let query = if from_home {
            self.home_query.clone()
        } else {
            self.query.clone()
        };
        let query = query.trim().to_owned();
        if query.is_empty() {
            return;
        }
        if !force && let Some(verse) = self.parse_verse(&query) {
            self.open_verse(verse);
            return;
        }
        if from_home
            && !force
            && let Some(first) = self.find_surahs(&query).first()
        {
            let number = numeral(&first["n"]) as u16;
            if valid([number, 1]) {
                self.open_verse([number, 1]);
                return;
            }
        }
        self.query = query.clone();
        let edition = self
            .store
            .settings
            .translations
            .iter()
            .find(|e| !e.starts_with("qe:"))
            .map_or("en.sahih", String::as_str);
        let key = Request::Search(query, edition.into());
        self.search = Some(key.clone());
        self.errors.remove(&key);
        self.prune();
        self.request(key);
        self.navigate(Screen::Search);
    }
    fn find_surahs(&self, query: &str) -> Vec<&Value> {
        let query = query.trim();
        let Some(surahs) = self.data(&Request::Surahs) else {
            return vec![];
        };
        if query.is_empty() {
            return rows(surahs).iter().collect();
        }
        if api::is_arabic(query) {
            let query = api::strip_marks(query).replace('ٱ', "ا");
            return rows(surahs)
                .iter()
                .filter(|s| {
                    api::strip_marks(str_at(s, "ar"))
                        .replace('ٱ', "ا")
                        .contains(&query)
                })
                .collect();
        }
        let normalize = |v: &str| {
            v.to_ascii_lowercase()
                .chars()
                .filter(char::is_ascii_alphanumeric)
                .collect::<String>()
        };
        let q = normalize(query);
        if q.is_empty() {
            return vec![];
        }
        rows(surahs)
            .iter()
            .filter(|s| {
                let name = normalize(str_at(s, "en")) + "|" + &normalize(str_at(s, "meaning"));
                name.contains(&q)
                    || name
                        .replace("aa", "a")
                        .replace("ee", "i")
                        .replace("oo", "u")
                        .contains(&q.replace("aa", "a"))
                    || q.parse::<u64>().ok() == s["n"].as_u64()
            })
            .collect()
    }
    fn setting(&mut self, name: &str, kind: &str, value: &Value) -> bool {
        let st = &mut self.store.settings;
        let index = value["index"].as_u64().map(|i| i as usize);
        let boolean = value.as_bool();
        match name {
            "arabic_size" => {
                if let Some(i) = index.filter(|&i| i < 4) {
                    st.arabic_size = i;
                }
            }
            "spacing" => {
                if let Some(i) = index.filter(|&i| i < 3) {
                    st.spacing = i;
                }
            }
            "speed" => {
                if let Some(i) = index.filter(|&i| i < SPEEDS.len()) {
                    st.speed = i;
                    self.command(Audio::Speed(SPEEDS[i]));
                }
            }
            "repeat" => {
                if let Some(i) = index.filter(|&i| i < REPEATS.len()) {
                    st.repeat = i;
                    self.player.repeats = REPEATS[i].max(0);
                }
            }
            "spoken" => {
                if let Some((_, id)) = index.and_then(|i| store::SPOKEN.get(i)) {
                    st.spoken = (*id).into();
                }
            }
            "volume" => {
                if let Some(v) = value.as_f64() {
                    st.volume = v.clamp(0., 1.);
                    self.command(Audio::Volume(v));
                    if kind != "commit" {
                        return false;
                    }
                }
            }
            "arabic_font" => {
                if let Some(i) = index {
                    let fonts = self.fonts.borrow();
                    st.arabic_font = fonts
                        .installed
                        .iter()
                        .take(4)
                        .nth(i)
                        .map_or("system", |f| f.1)
                        .into();
                }
            }
            "sleep" => {
                if let Some(i) = index.filter(|&i| i < SLEEP.len()) {
                    self.sleep = i;
                    self.sleep_at = (SLEEP[i] > 0)
                        .then(|| Instant::now() + Duration::from_secs(SLEEP[i] as u64 * 60));
                    return true;
                }
            }
            _ => {
                let Some(enabled) = boolean else {
                    return false;
                };
                match name {
                    "show_translation" => st.show_translation = enabled,
                    "continuous" => st.continuous = enabled,
                    "auto_next_surah" => st.auto_next_surah = enabled,
                    "basmala_audio" => st.basmala_audio = enabled,
                    "follow" => st.follow = enabled,
                    "notch" => st.notch = enabled,
                    "taskbar" => st.taskbar = enabled,
                    "cache" => {
                        st.cache = enabled;
                        self.api.enabled.store(enabled, Ordering::Relaxed);
                        if !enabled {
                            self.api.clear();
                        }
                    }
                    _ => return false,
                }
            }
        }
        self.store.save_settings();
        if name == "show_translation" {
            self.refresh_translations();
        }
        true
    }
    fn action(&mut self, input: Input, effects: &mut Vec<Value>) -> bool {
        let id = input.id.as_str();
        let kind = input.kind.as_str();
        let value = input.value;
        let subject = id.split(':').next().unwrap_or("");
        let tail = id.split_once(':').map_or("", |(_, rest)| rest);
        match subject {
            "nav" => {
                if tail == "back" {
                    self.back();
                } else if let Some(screen) = Screen::parse(tail) {
                    if screen == Screen::Home {
                        self.trail.clear();
                        self.screen = Screen::Home;
                        self.ensure_page();
                    } else {
                        self.navigate(screen);
                    }
                }
            }
            "s" | "qs" | "fs" => {
                if let Ok(s) = tail.parse() {
                    self.open_verse([s, 1]);
                }
            }
            "go" | "play" | "playfrom" | "bm" => {
                let Some([s, a]) = store::reference(tail) else {
                    return false;
                };
                match subject {
                    "go" => self.open_verse([s, a]),
                    "bm" => self.store.toggle_bookmark(s, a),
                    "play"
                        if self.player.verse == Some([s, a])
                            && self.player.state.live()
                            && !self.player.basmala =>
                    {
                        self.toggle_play()
                    }
                    _ => self.play([s, a], subject == "play" && a == 1, true),
                }
            }
            "resume" => self.toggle_play(),
            "note" => match tail {
                "text" => {
                    self.note = value.as_str().unwrap_or("").chars().take(2000).collect();
                    if kind != "submit" {
                        return false;
                    }
                    self.store
                        .note(self.note_at[0], self.note_at[1], &self.note);
                    self.back();
                }
                "save" | "delete" => {
                    self.store.note(
                        self.note_at[0],
                        self.note_at[1],
                        if tail == "delete" { "" } else { &self.note },
                    );
                    self.back();
                }
                _ => {
                    if let Some([s, a]) = store::reference(tail) {
                        self.note_at = [s, a];
                        self.note = self
                            .store
                            .bookmark(s, a)
                            .map_or_else(String::new, |b| b.note.clone());
                        self.navigate(Screen::Note);
                    }
                }
            },
            "fav" if matches!(kind, "" | "click") => {
                if let Ok(s) = tail.parse::<u16>()
                    && valid([s, 1])
                {
                    let fav = &mut self.store.library.fav_surahs;
                    if let Some(i) = fav.iter().position(|&v| v == s) {
                        fav.remove(i);
                    } else {
                        fav.push(s);
                        fav.sort_unstable();
                    }
                    self.store.save_library();
                }
            }
            "page" => {
                let [s, a] = self.reader;
                let next = if tail == "next" {
                    a.saturating_add(PAGE).min(self.count(s).max(1))
                } else {
                    a.saturating_sub(PAGE).max(1)
                };
                if next != a {
                    self.reader[1] = next;
                    self.store.mark(s, next, None);
                }
            }
            "jump" if kind == "submit" => {
                self.jump_gen += 1;
                if let Some(a) = value
                    .as_str()
                    .and_then(|v| v.trim().parse::<u16>().ok())
                    .filter(|a| *a > 0 && *a <= self.count(self.reader[0]))
                {
                    self.reader[1] = a;
                    self.store.mark(self.reader[0], a, None);
                }
            }
            "plring" if !matches!(kind, "" | "click") => return false,
            "pl" | "plring" => match tail {
                "toggle" => self.toggle_play(),
                "prev" => self.step(-1),
                "next" => self.step(1),
                "stop" => self.halt(),
                "retry" => self.retry(),
                "surah" => self.play([self.reader[0], 1], true, true),
                _ => return false,
            },
            "rec" => {
                if !self
                    .data(&Request::Reciters)
                    .is_some_and(|list| rows(list).iter().any(|v| str_at(v, "id") == tail))
                {
                    return false;
                }
                self.store.settings.reciter = tail.into();
                self.store.save_settings();
                if self.player.state.live()
                    && let Some(verse) = self.player.verse
                {
                    self.play(verse, false, false);
                }
            }
            "rfav" => {
                let reciter = self.store.settings.reciter.clone();
                let fav = &mut self.store.settings.fav_reciters;
                if let Some(i) = fav.iter().position(|r| r == &reciter) {
                    fav.remove(i);
                } else {
                    fav.push(reciter);
                }
                self.store.save_settings();
            }
            "rq" => self.reciter_query = value.as_str().unwrap_or("").chars().take(100).collect(),
            "tr" => {
                if tail.is_empty() || tail.len() >= 60 {
                    return false;
                }
                if !self
                    .data(&Request::Editions)
                    .is_some_and(|v| rows(v).iter().any(|e| str_at(e, "id") == tail))
                {
                    return false;
                }
                let tr = &mut self.store.settings.translations;
                if value.as_bool() == Some(true) {
                    if tr.len() < 4 && !tr.iter().any(|e| e == tail) {
                        tr.push(tail.into());
                    }
                } else {
                    tr.retain(|e| e != tail);
                }
                self.store.save_settings();
                self.prune();
                self.refresh_translations();
            }
            "hq" => match tail {
                "clear" => self.home_query.clear(),
                "search" => self.search(true, true),
                _ => {
                    self.home_query = value.as_str().unwrap_or("").chars().take(160).collect();
                    if kind == "submit" {
                        self.search(true, false);
                    }
                }
            },
            "q" => {
                self.query = value.as_str().unwrap_or("").chars().take(160).collect();
                self.search = None;
                if kind == "submit" {
                    self.search(false, true);
                }
            }
            "search" => self.search(false, true),
            "set" => return self.setting(tail, kind, &value),
            "range" => {
                let [s, a] = self.player.verse.unwrap_or(self.reader);
                self.scope_range(s);
                let mut range = self.player.range.unwrap_or([a, a]);
                if tail == "on" {
                    self.player.loop_range = value.as_bool() == Some(true);
                    self.player.range = Some(range);
                    if self.player.loop_range
                        && self.player.verse.is_some()
                        && (a < range[0] || a > range[1])
                    {
                        self.play([s, range[0]], false, true);
                    }
                } else if kind == "submit"
                    && let Some(n) = value.as_str().and_then(|n| n.trim().parse::<u16>().ok())
                {
                    range[usize::from(tail == "to")] = n.clamp(1, self.count(s).max(1));
                    range.sort_unstable();
                    self.player.range = Some(range);
                }
            }
            "keys" => match value["key"].as_str() {
                Some("Space") => self.toggle_play(),
                Some("Right") => self.step(1),
                Some("Left") => self.step(-1),
                Some("B") => {
                    let [s, a] = if self.screen == Screen::Listen {
                        self.player.verse.unwrap_or(self.reader)
                    } else {
                        self.reader
                    };
                    self.store.toggle_bookmark(s, a);
                }
                Some("Escape") => self.back(),
                _ => return false,
            },
            "cache" if tail == "clear" => self.api.clear(),
            "data" if tail == "open" => effects.extend(self.store.opened_folder()),
            "source" if tail == "tanzil" => {
                effects.push(json!({"type":"open","target":"https://tanzil.net/"}))
            }
            "source" if tail == "quranenc" => {
                effects.push(json!({"type":"open","target":"https://quranenc.com/"}))
            }
            "hist" if tail == "clear" => self.store.clear_history(),
            "listen" if tail == "more" => self.listen_more = !self.listen_more,
            "retry" => {
                let key = match tail {
                    "surahs" => Some(Request::Surahs),
                    "reciters" => Some(Request::Reciters),
                    "tr-editions" => Some(Request::Editions),
                    _ => tail.rsplit_once(':').and_then(|(prefix, chapter)| {
                        let s = chapter
                            .parse::<u16>()
                            .ok()
                            .filter(|s| (1..=114).contains(s))?;
                        if prefix == "text" {
                            Some(Request::Text(s))
                        } else {
                            prefix
                                .strip_prefix("tr:")
                                .map(|ed| Request::Translation(s, ed.into()))
                        }
                    }),
                };
                if let Some(key) = key {
                    self.errors.remove(&key);
                    self.request(key);
                }
            }
            "tile" | "bar" => {
                effects.push(json!({"type":"close_popup"}));
                if tail == "hide" {
                    self.store.settings.taskbar = false;
                    self.store.save_settings();
                } else {
                    if tail == "read" {
                        if let Some(verse) = self.player.verse.or(self.store.library.last_read) {
                            self.open_verse(verse);
                        }
                    } else if tail == "listen" {
                        self.navigate(Screen::Listen);
                    }
                    self.show_once = true;
                }
            }
            _ => return false,
        }
        true
    }
    fn host(&mut self, input: Input, effects: &mut Vec<Value>) -> bool {
        match input.ty.as_str() {
            "hello" => {
                self.taskbar = input.taskbar.unwrap_or(false);
                self.apply_theme(&input);
                self.request(Request::Surahs);
                true
            }
            "taskbar" => {
                self.taskbar = input.on.unwrap_or(false);
                true
            }
            "preview_open" | "popup_open" => {
                if input.ty == "preview_open" {
                    self.preview = true;
                } else {
                    self.popup = true;
                }
                self.request(Request::Surahs);
                if let Some([s, _]) = self.player.verse {
                    self.ensure_reader(s);
                }
                true
            }
            "preview_close" => {
                self.preview = false;
                true
            }
            "popup_close" => {
                self.popup = false;
                true
            }
            "page_open" => {
                self.page_open = true;
                self.ensure_page();
                true
            }
            "page_close" => {
                self.page_open = false;
                true
            }
            "theme" => {
                self.apply_theme(&input);
                self.fonts.borrow_mut().clear();
                true
            }
            "layout" if input.target == "tile" && input.width > 0. && input.height > 0. => {
                self.width = input.width;
                self.height = input.height;
                true
            }
            "hotkey" => {
                self.show_once = true;
                true
            }
            "event" => self.action(input, effects),
            _ => false,
        }
    }
    fn apply_theme(&mut self, input: &Input) {
        self.dark = input
            .dark
            .or_else(|| input.theme["dark"].as_bool())
            .unwrap_or(self.dark);
        if let Some(accent) = input
            .accent
            .as_deref()
            .or_else(|| input.theme["accent"].as_str())
        {
            self.accent = accent.into();
        }
    }
    fn tick(&mut self) -> bool {
        if self.sleep_at.is_some_and(|t| Instant::now() >= t) {
            self.sleep_at = None;
            self.sleep = 0;
            self.halt();
            self.player.error = Some("Sleep timer ended.".into());
            return true;
        }
        if !self.player.state.live()
            && !self.trimmed
            && self.last_use.elapsed() >= Duration::from_secs(60)
        {
            self.fonts.borrow_mut().clear();
            self.trimmed = true;
            trim_working_set();
        }
        false
    }
}

fn trim_working_set() {
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, SetProcessWorkingSetSize};
    // -1 and -1 ask Windows to trim the current process without changing its limits.
    unsafe { SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX) };
}

fn read_messages(sender: Sender<Message>) {
    for line in io::stdin().lock().lines() {
        let Ok(line) = line else {
            break;
        };
        if let Ok(input) = serde_json::from_str(&line)
            && sender.send(Message::Host(input)).is_err()
        {
            return;
        }
    }
    let _ = sender.send(Message::Eof);
}
fn run(mut app: App, inbox: Receiver<Message>, mut out: impl Write) -> io::Result<()> {
    let mut started = false;
    loop {
        let mut effects = Vec::new();
        let mut dirty = match inbox.recv_timeout(Duration::from_secs(1)) {
            Ok(Message::Host(input)) if input.ty == "shutdown" => break,
            Ok(Message::Host(input)) => {
                if input.ty == "hello" {
                    started = true;
                }
                app.host(input, &mut effects)
            }
            Ok(Message::Data(req, result)) => app.complete(req, result),
            Ok(Message::Audio(event)) => app.on_audio(event),
            Ok(Message::Button(button)) => app.press(button),
            Ok(Message::Eof) | Err(RecvTimeoutError::Disconnected) => break,
            Err(RecvTimeoutError::Timeout) => false,
        };
        dirty |= app.tick();
        if started && dirty {
            app.last_use = Instant::now();
            app.trimmed = false;
            app.show_media();
            for (surface, value) in app.views() {
                let line = value.to_string();
                let mut hasher = DefaultHasher::new();
                line.hash(&mut hasher);
                let digest = hasher.finish();
                if app.sent.get(surface) != Some(&digest) {
                    writeln!(out, "{line}")?;
                    app.sent.insert(surface, digest);
                }
            }
        }
        if app.show_once {
            app.show_once = false;
            effects.push(json!({"type":"show"}));
        }
        for effect in effects {
            writeln!(out, "{effect}")?;
        }
        out.flush()?;
    }
    app.command(Audio::Quit);
    Ok(())
}
fn main() {
    let (sender, inbox) = mpsc::channel();
    let reader = sender.clone();
    thread::spawn(move || read_messages(reader));
    if let Err(error) = run(
        App::new(sender),
        inbox,
        io::BufWriter::new(io::stdout().lock()),
    ) && error.kind() != io::ErrorKind::BrokenPipe
    {
        eprintln!("Quran connection to Fenn failed: {error}");
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_ayahs_own_file_is_accepted() {
        let url = "https://cdn.islamic.network/quran/audio/64/ur.khan/3709.mp3";
        assert!(is_ayah_file(url, 3709));
        assert!(!is_ayah_file(url, 3708));
        assert!(!is_ayah_file(url, 709));
        assert!(!is_ayah_file("https://cdn.islamic.network/3709/", 3709));
    }
}
