use crate::http::wide;
use std::{
    ptr,
    sync::mpsc::{self, Receiver, RecvTimeoutError, Sender},
    thread,
    time::{Duration, Instant},
};
use windows_sys::Win32::Media::Multimedia::{mciGetErrorStringW, mciSendStringW};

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
    Quit,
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

pub fn start(report: impl Fn(Event) + Send + 'static) -> (Sender<Command>, thread::JoinHandle<()>) {
    let (out, input) = mpsc::channel();
    let thread = thread::spawn(move || Engine::new(report).run(input));
    (out, thread)
}
const ALIASES: [&str; 2] = ["fq_a", "fq_b"];
const POLL: Duration = Duration::from_millis(200);

fn decode(buffer: &[u16]) -> String {
    String::from_utf16_lossy(&buffer[..buffer.iter().position(|&n| n == 0).unwrap_or(buffer.len())])
}
fn mci(command: &str) -> Result<String, String> {
    let command = wide(command);
    let mut buffer = [0u16; 512];
    // The supplied wide command and return buffer are alive through the MCI call.
    let code = unsafe {
        mciSendStringW(
            command.as_ptr(),
            buffer.as_mut_ptr(),
            buffer.len() as u32,
            ptr::null_mut(),
        )
    };
    if code == 0 {
        return Ok(decode(&buffer));
    }
    let mut error = [0u16; 256];
    if unsafe { mciGetErrorStringW(code, error.as_mut_ptr(), error.len() as u32) } != 0 {
        Err(decode(&error))
    } else {
        Err(format!("MCI error {code}"))
    }
}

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
struct Playing {
    token: u64,
    device: usize,
    length: u64,
    position: u64,
    moved: Instant,
    paused: bool,
}
struct Engine<F> {
    report: F,
    opened: [bool; 2],
    current: Option<Playing>,
    next: Option<(usize, Vec<String>, u64)>,
    volume: f64,
    speed: f64,
}
impl<F: Fn(Event)> Engine<F> {
    fn new(report: F) -> Self {
        Self {
            report,
            opened: [false; 2],
            current: None,
            next: None,
            volume: 0.8,
            speed: 1.,
        }
    }
    fn close(&mut self, device: usize) {
        if self.opened[device] {
            let _ = mci(&format!("close {}", ALIASES[device]));
            self.opened[device] = false;
        }
    }
    fn close_all(&mut self) {
        self.current = None;
        self.next = None;
        self.close(0);
        self.close(1);
    }
    fn open(&mut self, device: usize, urls: &[String]) -> Result<u64, String> {
        let alias = ALIASES[device];
        let mut error = "No supported audio address.".to_owned();
        for safe in urls.iter().filter_map(|url| safe_url(url)) {
            self.close(device);
            match mci(&format!("open \"{safe}\" type mpegvideo alias {alias}")) {
                Ok(_) => self.opened[device] = true,
                Err(problem) => {
                    error = problem;
                    continue;
                }
            }
            let _ = mci(&format!("set {alias} time format milliseconds"));
            let length = self.number(device, "length");
            if length > 0 {
                return Ok(length);
            }
            error = "The audio stream did not report a duration.".into();
        }
        self.close(device);
        Err(error)
    }
    fn number(&self, device: usize, key: &str) -> u64 {
        mci(&format!("status {} {key}", ALIASES[device]))
            .ok()
            .and_then(|n| n.trim().parse().ok())
            .unwrap_or(0)
    }
    fn apply(&self, device: usize) {
        let alias = ALIASES[device];
        let _ = mci(&format!(
            "setaudio {alias} volume to {}",
            (self.volume * 1000.).round() as u32
        ));
        let _ = mci(&format!(
            "set {alias} speed {}",
            (self.speed * 1000.).round() as u32
        ));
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
    fn play(&mut self, token: u64, urls: Vec<String>, next_urls: Vec<String>, offset: u64) {
        if let Some(old) = self.current.take() {
            self.close(old.device);
        }
        let pre = self.next.take();
        let chosen = match pre {
            Some((device, expected, length)) if expected == urls => Ok((device, length)),
            Some((device, _, _)) => {
                self.close(device);
                self.open(0, &urls).map(|n| (0, n))
            }
            None => self.open(0, &urls).map(|n| (0, n)),
        };
        let (device, length) = match chosen {
            Ok(value) => value,
            Err(error) => {
                self.emit(token, Status::Error, offset, 0, error);
                return;
            }
        };
        self.apply(device);
        let position = offset.min(length.saturating_sub(200));
        let alias = ALIASES[device];
        let command = if position > 0 {
            format!("play {alias} from {position}")
        } else {
            format!("play {alias}")
        };
        if let Err(error) = mci(&command) {
            self.close(device);
            self.emit(token, Status::Error, offset, 0, error);
            return;
        }
        self.current = Some(Playing {
            token,
            device,
            length,
            position,
            moved: Instant::now(),
            paused: false,
        });
        self.emit(token, Status::Playing, position, length, String::new());
        if !next_urls.is_empty() {
            let device = 1 - device;
            if let Ok(length) = self.open(device, &next_urls) {
                self.next = Some((device, next_urls, length));
            }
        }
    }
    fn poll(&mut self) {
        let Some(mut current) = self.current.take() else {
            return;
        };
        if current.paused {
            self.current = Some(current);
            return;
        }
        let mode = mci(&format!("status {} mode", ALIASES[current.device]));
        let pos = self.number(current.device, "position");
        if current.position != pos {
            current.position = pos;
            current.moved = Instant::now();
        }
        let stopped = mode.as_deref() == Ok("stopped");
        if mode.is_err()
            || current.moved.elapsed() > Duration::from_secs(20)
            || (stopped && (current.moved.elapsed() > Duration::from_millis(1200) || pos > 0))
        {
            self.close(current.device);
            if stopped && pos >= current.length.saturating_sub(400) {
                self.emit(
                    current.token,
                    Status::Ended,
                    pos,
                    current.length,
                    String::new(),
                );
            } else {
                self.emit(
                    current.token,
                    Status::Error,
                    pos,
                    current.length,
                    "Recitation stopped or the stream stalled.".into(),
                );
            }
        } else {
            self.emit(
                current.token,
                Status::Progress,
                pos,
                current.length,
                String::new(),
            );
            self.current = Some(current);
        }
    }
    fn pause_resume(&mut self, pause: bool) {
        let Some(current) = &mut self.current else {
            return;
        };
        if current.paused == pause {
            return;
        }
        let operation = if pause { "pause" } else { "resume" };
        if mci(&format!("{operation} {}", ALIASES[current.device])).is_err() {
            return;
        }
        current.paused = pause;
        current.moved = Instant::now();
        let (device, token, length) = (current.device, current.token, current.length);
        let position = self.number(device, "position");
        self.emit(
            token,
            if pause {
                Status::Paused
            } else {
                Status::Playing
            },
            position,
            length,
            String::new(),
        );
    }
    fn run(mut self, commands: Receiver<Command>) {
        loop {
            let incoming = if self.current.as_ref().is_some_and(|p| !p.paused) {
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
                Ok(Command::Stop) => self.close_all(),
                Ok(Command::Pause) => self.pause_resume(true),
                Ok(Command::Resume) => self.pause_resume(false),
                Ok(Command::Volume(value)) => {
                    self.volume = value.clamp(0., 1.);
                    if let Some(c) = &self.current {
                        self.apply(c.device);
                    }
                }
                Ok(Command::Speed(value)) => {
                    self.speed = value.clamp(0.5, 2.);
                    if let Some(c) = &self.current {
                        self.apply(c.device);
                    }
                }
                Err(RecvTimeoutError::Timeout) => self.poll(),
                Ok(Command::Quit) | Err(RecvTimeoutError::Disconnected) => break,
            }
        }
        self.close_all();
    }
}
