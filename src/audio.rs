use std::{
    sync::{
        Arc,
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
    },
    thread,
    time::{Duration, Instant},
};
use windows::{
    Foundation::{TimeSpan, TypedEventHandler, Uri},
    Media::{
        Core::MediaSource,
        MediaPlaybackStatus, MediaPlaybackType,
        Playback::{IMediaPlaybackSource, MediaPlayer, MediaPlayerAudioCategory},
        SystemMediaTransportControls, SystemMediaTransportControlsButton as Key,
        SystemMediaTransportControlsTimelineProperties,
    },
    core::HSTRING,
};

pub enum Command {
    Play {
        token: u64,
        urls: Vec<String>,
        next: Vec<String>,
        offset: u64,
    },
    Pause,
    Resume,
    Stop,
    Volume(f64),
    Speed(f64),
    Show(NowPlaying),
    Stream(u64, Signal),
    Quit,
}
/// What Windows shows on its media controls.
#[derive(Clone, Eq, PartialEq)]
pub struct NowPlaying {
    pub title: String,
    pub artist: String,
    pub state: Shown,
}
#[derive(Clone, Copy, Eq, PartialEq)]
pub enum Shown {
    Playing,
    Paused,
    Stopped,
}
pub enum Signal {
    Opened,
    Ended,
    Failed(String),
}
#[derive(Clone, Copy, Eq, PartialEq)]
pub enum Status {
    Playing,
    Paused,
    Progress,
    Ended,
    Error,
}
pub struct Event {
    pub token: u64,
    pub status: Status,
    pub position: u64,
    pub length: u64,
    pub message: String,
}
/// A media key, or a button on headphones or Windows' media controls.
#[derive(Clone, Copy, Eq, PartialEq)]
pub enum Button {
    Play,
    Pause,
    Stop,
    Next,
    Previous,
}
type Report = Box<dyn Fn(Event) + Send>;
type Press = Arc<dyn Fn(Button) + Send + Sync>;

pub fn start(
    report: impl Fn(Event) + Send + 'static,
    press: impl Fn(Button) + Send + Sync + 'static,
) -> Sender<Command> {
    let (out, input) = mpsc::channel();
    let signals = out.clone();
    thread::spawn(move || Engine::new(Box::new(report), Arc::new(press), signals).run(input));
    out
}
const POLL: Duration = Duration::from_millis(200);
const STALL: Duration = Duration::from_secs(20);

fn safe_url(url: &str) -> Option<String> {
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))?;
    let (host, path) = rest.split_once('/')?;
    if !matches!(
        host,
        "cdn.islamic.network"
            | "verses.quran.com"
            | "mirrors.quranicaudio.com"
            | "audio.qurancdn.com"
            | "download.quranicaudio.com"
            | "everyayah.com"
            | "www.everyayah.com"
            | "cdn.alquran.cloud"
            | "audio-cdn.tarteel.ai"
    ) || path.is_empty()
        || path.bytes().any(|b| b <= b' ' || matches!(b, b'"' | b'\\'))
    {
        return None;
    }
    Some(format!("https://{rest}"))
}
fn millis(time: TimeSpan) -> u64 {
    u64::try_from(time.Duration / 10_000).unwrap_or(0)
}

/// One ayah's stream. It starts loading as soon as it is created and never
/// blocks; Windows reports back through `Command::Stream`.
struct Deck {
    id: u64,
    urls: Vec<String>,
    tried: usize,
    player: MediaPlayer,
    source: Option<MediaSource>,
    length: u64,
    failed: Option<String>,
}
impl Deck {
    fn load(id: u64, urls: Vec<String>, signals: &Sender<Command>) -> Result<Self, String> {
        let player = Self::player(id, signals).map_err(|e| e.message())?;
        let mut deck = Self {
            id,
            urls,
            tried: 0,
            player,
            source: None,
            length: 0,
            failed: None,
        };
        deck.open_next("No supported audio address.".into());
        Ok(deck)
    }
    fn player(id: u64, signals: &Sender<Command>) -> windows::core::Result<MediaPlayer> {
        let player = MediaPlayer::new()?;
        // The engine keeps one set of media controls for the whole recitation.
        player.CommandManager()?.SetIsEnabled(false)?;
        player.SetAutoPlay(false)?;
        player.SetAudioCategory(MediaPlayerAudioCategory::Media)?;
        let out = signals.clone();
        player.MediaOpened(&TypedEventHandler::new(move |_, _| {
            let _ = out.send(Command::Stream(id, Signal::Opened));
            Ok(())
        }))?;
        let out = signals.clone();
        player.MediaEnded(&TypedEventHandler::new(move |_, _| {
            let _ = out.send(Command::Stream(id, Signal::Ended));
            Ok(())
        }))?;
        let out = signals.clone();
        player.MediaFailed(&TypedEventHandler::new(
            move |_, _| {
                let message = "The audio stream could not be played.".to_owned();
                let _ = out.send(Command::Stream(id, Signal::Failed(message)));
                Ok(())
            },
        ))?;
        Ok(player)
    }
    /// Opens the next address that works, or records why none did.
    fn open_next(&mut self, mut error: String) {
        self.length = 0;
        self.release();
        while let Some(url) = self.urls.get(self.tried) {
            self.tried += 1;
            let Some(safe) = safe_url(url) else {
                continue;
            };
            let opened = Uri::CreateUri(&HSTRING::from(safe))
                .and_then(|uri| MediaSource::CreateFromUri(&uri))
                .and_then(|source| self.player.SetSource(&source).map(|()| source));
            match opened {
                Ok(source) => {
                    self.source = Some(source);
                    self.failed = None;
                    return;
                }
                Err(problem) => error = problem.message(),
            }
        }
        self.failed = Some(error);
    }
    fn release(&mut self) {
        if let Some(source) = self.source.take() {
            let _ = self.player.SetSource(None::<&IMediaPlaybackSource>);
            let _ = source.Close();
        }
    }
    fn opened(&mut self) {
        self.length = self
            .player
            .PlaybackSession()
            .and_then(|s| s.NaturalDuration())
            .map_or(0, millis);
    }
    fn position(&self) -> u64 {
        self.player
            .PlaybackSession()
            .and_then(|s| s.Position())
            .map_or(0, millis)
    }
    fn seek(&self, position: u64) {
        let time = TimeSpan {
            Duration: position as i64 * 10_000,
        };
        let _ = self
            .player
            .PlaybackSession()
            .and_then(|s| s.SetPosition(time));
    }
    fn volume(&self, value: f64) {
        let _ = self.player.SetVolume(value);
    }
    fn speed(&self, value: f64) {
        let _ = self
            .player
            .PlaybackSession()
            .and_then(|s| s.SetPlaybackRate(value));
    }
}
impl Drop for Deck {
    fn drop(&mut self) {
        let _ = self.player.Pause();
        self.release();
        let _ = self.player.Close();
    }
}

struct Playing {
    deck: Deck,
    token: u64,
    offset: u64,
    next: Vec<String>,
    started: bool,
    paused: bool,
    position: u64,
    moved: Instant,
}
/// Windows' media controls. The player exists only to own them.
struct Controls {
    _player: MediaPlayer,
    smtc: SystemMediaTransportControls,
}
impl Controls {
    fn new(press: Press) -> windows::core::Result<Self> {
        let player = MediaPlayer::new()?;
        player.CommandManager()?.SetIsEnabled(false)?;
        let smtc = player.SystemMediaTransportControls()?;
        smtc.SetIsPlayEnabled(true)?;
        smtc.SetIsPauseEnabled(true)?;
        smtc.SetIsStopEnabled(true)?;
        smtc.SetIsNextEnabled(true)?;
        smtc.SetIsPreviousEnabled(true)?;
        smtc.ButtonPressed(&TypedEventHandler::<
            SystemMediaTransportControls,
            windows::Media::SystemMediaTransportControlsButtonPressedEventArgs,
        >::new(move |_, args| {
            let button = match args.ok()?.Button()? {
                Key::Play => Button::Play,
                Key::Pause => Button::Pause,
                Key::Stop => Button::Stop,
                Key::Next => Button::Next,
                Key::Previous => Button::Previous,
                _ => return Ok(()),
            };
            press(button);
            Ok(())
        }))?;
        Ok(Self {
            _player: player,
            smtc,
        })
    }
    fn show(&self, now: &NowPlaying) -> windows::core::Result<()> {
        self.smtc.SetIsEnabled(true)?;
        let display = self.smtc.DisplayUpdater()?;
        // Shown as a video because Fenn searches online for the lyrics of anything
        // typed as music.
        display.SetType(MediaPlaybackType::Video)?;
        let video = display.VideoProperties()?;
        video.SetTitle(&HSTRING::from(&now.title))?;
        video.SetSubtitle(&HSTRING::from(&now.artist))?;
        display.Update()?;
        self.smtc.SetPlaybackStatus(match now.state {
            Shown::Playing => MediaPlaybackStatus::Playing,
            Shown::Paused => MediaPlaybackStatus::Paused,
            Shown::Stopped => MediaPlaybackStatus::Stopped,
        })
    }
    fn timeline(&self, position: u64, length: u64, speed: f64) -> windows::core::Result<()> {
        let time = |ms: u64| TimeSpan {
            Duration: ms as i64 * 10_000,
        };
        let timeline = SystemMediaTransportControlsTimelineProperties::new()?;
        timeline.SetStartTime(time(0))?;
        timeline.SetMinSeekTime(time(0))?;
        timeline.SetEndTime(time(length))?;
        timeline.SetMaxSeekTime(time(length))?;
        timeline.SetPosition(time(position.min(length)))?;
        self.smtc.SetPlaybackRate(speed)?;
        self.smtc.UpdateTimelineProperties(&timeline)
    }
}

struct Engine {
    report: Report,
    signals: Sender<Command>,
    controls: Option<Controls>,
    current: Option<Playing>,
    next: Option<Deck>,
    decks: u64,
    timed: Instant,
    volume: f64,
    speed: f64,
}
impl Engine {
    fn new(report: Report, press: Press, signals: Sender<Command>) -> Self {
        Self {
            report,
            signals,
            controls: Controls::new(press).ok(),
            current: None,
            next: None,
            decks: 0,
            timed: Instant::now(),
            volume: 0.8,
            speed: 1.,
        }
    }
    fn emit(&self, token: u64, status: Status, position: u64, length: u64, message: String) {
        (self.report)(Event {
            token,
            status,
            position,
            length,
            message,
        });
    }
    /// Tells Windows how far into the ayah the recitation is.
    fn timeline(&mut self) {
        if let (Some(controls), Some(current)) = (&self.controls, &self.current)
            && current.started
        {
            let position = current.deck.position();
            let _ = controls.timeline(position, current.deck.length, self.speed);
            self.timed = Instant::now();
        }
    }
    fn load(&mut self, urls: Vec<String>) -> Result<Deck, String> {
        self.decks += 1;
        Deck::load(self.decks, urls, &self.signals)
    }
    fn play(&mut self, token: u64, urls: Vec<String>, next: Vec<String>, offset: u64) {
        self.current = None;
        let ready = self
            .next
            .take()
            .filter(|deck| deck.urls == urls && deck.failed.is_none());
        let deck = match ready.map_or_else(|| self.load(urls), Ok) {
            Ok(deck) => deck,
            Err(error) => return self.emit(token, Status::Error, offset, 0, error),
        };
        self.current = Some(Playing {
            deck,
            token,
            offset,
            next,
            started: false,
            paused: false,
            position: offset,
            moved: Instant::now(),
        });
        self.begin();
    }
    /// Starts the current ayah once its stream is open, then loads the next one.
    fn begin(&mut self) {
        let Some(mut current) = self.current.take() else {
            return;
        };
        if let Some(error) = current.deck.failed.take() {
            return self.emit(current.token, Status::Error, current.offset, 0, error);
        }
        let length = current.deck.length;
        if current.started || length == 0 {
            self.current = Some(current);
            return;
        }
        let position = current.offset.min(length.saturating_sub(200));
        if position > 0 {
            current.deck.seek(position);
        }
        current.deck.volume(self.volume);
        current.deck.speed(self.speed);
        if let Err(error) = current.deck.player.Play() {
            return self.emit(current.token, Status::Error, position, 0, error.message());
        }
        current.started = true;
        current.position = position;
        current.moved = Instant::now();
        let next = std::mem::take(&mut current.next);
        self.emit(
            current.token,
            Status::Playing,
            position,
            length,
            String::new(),
        );
        self.current = Some(current);
        if !next.is_empty() {
            self.next = self.load(next).ok();
        }
    }
    fn signal(&mut self, id: u64, signal: Signal) {
        let current = self.current.as_mut().map(|c| &mut c.deck);
        let Some(deck) = current
            .into_iter()
            .chain(self.next.as_mut())
            .find(|d| d.id == id)
        else {
            return;
        };
        match signal {
            Signal::Opened => {
                deck.opened();
                if deck.length == 0 {
                    deck.open_next("The audio stream did not report a duration.".into());
                }
            }
            Signal::Failed(error) => deck.open_next(error),
            Signal::Ended => {
                if let Some(done) = self.current.take_if(|c| c.deck.id == id) {
                    let length = done.deck.length;
                    self.emit(done.token, Status::Ended, length, length, String::new());
                }
                return;
            }
        }
        if let Some(current) = self.current.as_mut().filter(|c| c.deck.id == id) {
            // A stream that broke midway resumes from the same place.
            if current.started && current.deck.length == 0 {
                current.started = false;
                current.offset = current.position;
            }
            self.begin();
        }
    }
    fn poll(&mut self) {
        let Some(current) = &mut self.current else {
            return;
        };
        let position = if current.started {
            current.deck.position()
        } else {
            current.position
        };
        if current.position != position {
            current.position = position;
            current.moved = Instant::now();
        }
        let (token, length) = (current.token, current.deck.length);
        if current.moved.elapsed() > STALL {
            self.current = None;
            let message = "Recitation stopped or the stream stalled.".into();
            self.emit(token, Status::Error, position, length, message);
        } else if current.started {
            self.emit(token, Status::Progress, position, length, String::new());
            if self.timed.elapsed() >= Duration::from_secs(1) {
                self.timeline();
            }
        }
    }
    fn pause(&mut self, pause: bool) {
        let Some(current) = &mut self.current else {
            return;
        };
        if !current.started || current.paused == pause {
            return;
        }
        let player = &current.deck.player;
        let changed = if pause {
            player.Pause()
        } else {
            player.Play()
        };
        if changed.is_err() {
            return;
        }
        current.paused = pause;
        current.moved = Instant::now();
        let status = if pause {
            Status::Paused
        } else {
            Status::Playing
        };
        let (token, length) = (current.token, current.deck.length);
        let position = current.deck.position();
        self.emit(token, status, position, length, String::new());
        self.timeline();
    }
    fn run(mut self, commands: Receiver<Command>) {
        loop {
            let incoming = if self.current.as_ref().is_some_and(|c| !c.paused) {
                commands.recv_timeout(POLL)
            } else {
                commands.recv().map_err(|_| RecvTimeoutError::Disconnected)
            };
            match incoming {
                Ok(Command::Play {
                    token,
                    urls,
                    next,
                    offset,
                }) => self.play(token, urls, next, offset),
                Ok(Command::Stop) => {
                    self.current = None;
                    self.next = None;
                }
                Ok(Command::Pause) => self.pause(true),
                Ok(Command::Resume) => self.pause(false),
                Ok(Command::Volume(value)) => {
                    self.volume = value.clamp(0., 1.);
                    if let Some(c) = &self.current {
                        c.deck.volume(self.volume);
                    }
                }
                Ok(Command::Speed(value)) => {
                    self.speed = value.clamp(0.5, 2.);
                    if let Some(c) = &self.current {
                        c.deck.speed(self.speed);
                    }
                }
                Ok(Command::Show(now)) => {
                    if let Some(controls) = &self.controls {
                        let _ = controls.show(&now);
                    }
                    self.timeline();
                }
                Ok(Command::Stream(id, signal)) => self.signal(id, signal),
                Err(RecvTimeoutError::Timeout) => self.poll(),
                Ok(Command::Quit) | Err(RecvTimeoutError::Disconnected) => break,
            }
        }
    }
}
