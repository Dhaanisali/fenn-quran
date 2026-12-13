use crate::http;
use serde_json::{Value, json};
use sha1::{Digest, Sha1};
use std::{
    collections::HashMap,
    fs,
    path::PathBuf,
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

const AQ: &str = "api.alquran.cloud";
const QC: &str = "api.quran.com";
const QE: &str = "quranenc.com";
const EA: &str = "everyayah.com";
const DAY: u64 = 86400;
const LANGS: [&str; 10] = ["en", "ta", "ur", "ml", "hi", "id", "bn", "tr", "fr", "ms"];

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub enum Request {
    Surahs,
    Reciters,
    Editions,
    Text(u16),
    Translation(u16, String),
    Audio(u16, String),
    Search(String, String),
}
type Result<T> = std::result::Result<T, String>;
pub struct Api {
    cache: Option<PathBuf>,
    pub enabled: AtomicBool,
    disk: Mutex<()>,
    hosts: Mutex<HashMap<&'static str, Instant>>,
}

pub fn rows(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}
pub fn str_at<'a>(value: &'a Value, key: &str) -> &'a str {
    value[key].as_str().unwrap_or("")
}
pub fn numeral(value: &Value) -> u64 {
    value
        .as_u64()
        .or_else(|| value.as_str()?.parse().ok())
        .unwrap_or(0)
}
fn encode(value: &str) -> String {
    let mut escaped = String::new();
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            escaped.push(char::from(byte));
        } else {
            use std::fmt::Write;
            let _ = write!(escaped, "%{byte:02X}");
        }
    }
    escaped
}
pub fn strip_marks(value: &str) -> String {
    use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};
    value
        .nfc()
        .filter(|&c| !is_combining_mark(c) && !matches!(c, 'ـ' | '\u{feff}'))
        .collect()
}
pub fn is_arabic(value: &str) -> bool {
    value
        .chars()
        .any(|c| ('\u{0600}'..='\u{06ff}').contains(&c))
}
fn skeleton(value: &str) -> String {
    strip_marks(value).replace('ٱ', "ا")
}

impl Api {
    pub fn new(data: Option<PathBuf>, enabled: bool) -> Self {
        Self {
            cache: data.map(|path| path.join("cache")),
            enabled: AtomicBool::new(enabled),
            disk: Mutex::new(()),
            hosts: Mutex::new(HashMap::new()),
        }
    }
    fn path(&self, key: &str) -> Option<PathBuf> {
        let digest = format!("{:x}", Sha1::digest(key.as_bytes()));
        Some(self.cache.as_ref()?.join(format!("{}.json", &digest[..24])))
    }
    fn get(&self, key: &str, max_age: Option<u64>) -> Option<Value> {
        if !self.enabled.load(Ordering::Relaxed) {
            return None;
        }
        let _guard = self.disk.lock().ok()?;
        let file = fs::File::open(self.path(key)?).ok()?;
        if let Some(age) = max_age
            && file
                .metadata()
                .ok()?
                .modified()
                .ok()?
                .elapsed()
                .ok()?
                .as_secs()
                > age
        {
            return None;
        }
        let data = serde_json::from_reader(std::io::BufReader::new(&file)).ok()?;
        let _ = file.set_modified(std::time::SystemTime::now());
        Some(data)
    }
    fn files(&self) -> Vec<(std::time::SystemTime, u64, PathBuf)> {
        self.cache
            .as_ref()
            .and_then(|path| fs::read_dir(path).ok())
            .into_iter()
            .flatten()
            .filter_map(|entry| {
                let entry = entry.ok()?;
                let name = entry.file_name().into_string().ok()?;
                if name.len() != 29
                    || !name.ends_with(".json")
                    || !name.as_bytes()[..24].iter().all(u8::is_ascii_hexdigit)
                {
                    return None;
                }
                let meta = entry.metadata().ok()?;
                meta.is_file().then(|| {
                    (
                        meta.modified().unwrap_or(std::time::UNIX_EPOCH),
                        meta.len(),
                        entry.path(),
                    )
                })
            })
            .collect()
    }
    pub fn size(&self) -> u64 {
        self.files().iter().map(|file| file.1).sum()
    }
    pub fn clear(&self) {
        let Ok(_guard) = self.disk.lock() else {
            return;
        };
        for (_, _, path) in self.files() {
            let _ = fs::remove_file(path);
        }
    }
    fn put(&self, key: &str, value: &Value) {
        let Ok(_guard) = self.disk.lock() else {
            return;
        };
        if !self.enabled.load(Ordering::Relaxed) {
            return;
        }
        let Some(path) = self.path(key) else {
            return;
        };
        let temp = path.with_extension("tmp");
        let Ok(bytes) = serde_json::to_vec(value) else {
            return;
        };
        if fs::create_dir_all(path.parent().unwrap()).is_err()
            || fs::write(&temp, bytes).is_err()
            || fs::rename(&temp, &path).is_err()
        {
            return;
        }
        let mut files = self.files();
        files.sort_unstable();
        let mut length: u64 = files.iter().map(|file| file.1).sum();
        for (_, len, path) in files {
            if length <= 10 * 1024 * 1024 {
                break;
            }
            if fs::remove_file(path).is_ok() {
                length -= len;
            }
        }
    }
    fn fetch(&self, host: &'static str, path: &str) -> Result<Option<Value>> {
        for attempt in 0..2 {
            let delay = {
                let mut hosts = self
                    .hosts
                    .lock()
                    .map_err(|_| "Provider request lock unavailable")?;
                let now = Instant::now();
                let start = hosts.get(host).copied().unwrap_or(now).max(now);
                hosts.insert(host, start + Duration::from_millis(250));
                start.saturating_duration_since(now)
            };
            thread::sleep(delay);
            let (status, data) = match http::get(host, path) {
                Ok(response) => response,
                Err(_) if attempt == 0 => continue,
                Err(error) => return Err(error),
            };
            match status {
                200 => {
                    return serde_json::from_slice(&data)
                        .map(Some)
                        .map_err(|e| e.to_string());
                }
                404 => return Ok(None),
                429 | 500..=599 if attempt == 0 => continue,
                _ => return Err(format!("The provider returned HTTP {status}.")),
            }
        }
        Err("Quran provider unavailable.".into())
    }
    fn data(
        &self,
        key: &str,
        age: Option<u64>,
        host: &'static str,
        path: &str,
        convert: impl FnOnce(Value) -> Result<Value>,
    ) -> Result<Value> {
        if let Some(data) = self.get(key, age) {
            return Ok(data);
        }
        let raw = self
            .fetch(host, path)?
            .ok_or("Not available from the provider.")?;
        let value = convert(raw)?;
        self.put(key, &value);
        Ok(value)
    }
    fn surahs(&self) -> Result<Value> {
        self.data("surahs:v1", Some(30*DAY), AQ,"/v1/surah", |raw| {
            let entries = rows(&raw["data"]);
            if entries.len()!=114 { return Err("The surah list is incomplete.".into()); }
            Ok(Value::Array(entries.iter().map(|s| json!({"n":s["number"], "ar":str_at(s,"name").replace("سُورَةُ ","").trim(),
                "en":s["englishName"],"meaning":s["englishNameTranslation"],"ayahs":s["numberOfAyahs"],"place":s["revelationType"]})).collect()))
        })
    }
    fn raw_text(&self, s: u16) -> Result<Value> {
        self.data(&format!("text:{s}:v1"),None,AQ,&format!("/v1/surah/{s}/quran-uthmani"), |raw| {
            let entries=rows(&raw["data"]["ayahs"]);
            if entries.is_empty() { return Err("The provider returned no verses.".into()); }
            let texts:Vec<_>=entries.iter().map(|a| str_at(a,"text").replace('\u{feff}',"")).collect();
            let sajda:Vec<_>=entries.iter().filter(|a| a["sajda"].is_object() || a["sajda"].as_bool()==Some(true)).map(|a|&a["numberInSurah"]).collect();
            Ok(json!({"ayahs":texts,"sajda":sajda,"source":"Tanzil Uthmani via AlQuran Cloud"}))
        }).or_else(|_| self.data(&format!("text-qc:{s}:v1"),None,QC,&format!("/api/v4/quran/verses/uthmani?chapter_number={s}"), |raw| {
            let entries=rows(&raw["verses"]);
            if entries.is_empty() { return Err("The provider returned no verses.".into()); }
            Ok(json!({"ayahs":entries.iter().map(|a|str_at(a,"text_uthmani").trim()).collect::<Vec<_>>(),
                "sajda":[],"source":"Uthmani text via Quran.com","prefixed":false}))
        }))
    }
    fn text(&self, s: u16) -> Result<Value> {
        let mut data = self.raw_text(s)?;
        let mut show = false;
        if s != 1 && s != 9 {
            if data["prefixed"].as_bool() == Some(false) {
                show = true;
            } else if let Ok(reference) = self.raw_text(1)
                && let (Some(first), Some(basmala)) =
                    (data["ayahs"][0].as_str(), reference["ayahs"][0].as_str())
            {
                let words: Vec<_> = first.split(' ').collect();
                let prefix: Vec<_> = basmala.split(' ').collect();
                if words.len() > 4
                    && prefix.len() == 4
                    && words
                        .iter()
                        .zip(prefix)
                        .all(|(a, b)| skeleton(a) == skeleton(b))
                {
                    data["ayahs"][0] = words[4..].join(" ").into();
                    show = true;
                }
            }
        }
        data["basmala"] = show.into();
        Ok(data)
    }
    fn qe_editions(&self) -> Result<Value> {
        self.data("qe-editions:v1",Some(DAY),QE,"/api/v1/translations/list", |raw| {
            Ok(Value::Array(rows(&raw["translations"]).iter().filter(|t| LANGS.contains(&str_at(t,"language_iso_code")))
                .map(|t| json!({"id":format!("qe:{}",str_at(t,"key")),"lang":t["language_iso_code"],"native":"",
                    "name":str_at(t,"title").split_once(" - ").map_or(str_at(t,"title"),|(_,title)|title),"version":t["version"]})).collect()))
        }).or_else(|error|self.get("qe-editions:v1",None).ok_or(error))
    }
    fn editions(&self) -> Result<Value> {
        let aq=self.data("tr-editions:v1",Some(7*DAY),AQ,"/v1/edition?type=translation", |raw| {
            Ok(Value::Array(rows(&raw["data"]).iter().filter(|e| LANGS.contains(&str_at(e,"language")) && str_at(e,"format")=="text")
                .map(|e|json!({"id":e["identifier"],"lang":e["language"],"name":e["englishName"],"native":e["name"]})).collect()))
        });
        combine([aq, self.qe_editions()])
    }
    fn translation(&self, s: u16, edition: &str) -> Result<Value> {
        if let Some(key) = edition.strip_prefix("qe:") {
            let editions = self.qe_editions()?;
            let version = rows(&editions)
                .iter()
                .find(|e| str_at(e, "id") == edition)
                .map(|e| &e["version"])
                .ok_or("Translation not available.")?;
            let version_key = version
                .as_str()
                .map_or_else(|| version.to_string(), str::to_owned);
            return self.data(
                &format!("tr:{edition}:{s}:{version_key}"),
                None,
                QE,
                &format!("/api/v1/translation/sura/{}/{s}", encode(key)),
                |raw| {
                    let mut entries = rows(&raw["result"]).to_vec();
                    if entries.is_empty() {
                        return Err("Translation not available.".into());
                    }
                    entries.sort_by_key(|r| numeral(&r["aya"]));
                    let ayahs: Vec<_> = entries
                        .iter()
                        .map(|r| {
                            if str_at(r, "footnotes").is_empty() {
                                r["translation"].clone()
                            } else {
                                json!([r["translation"], r["footnotes"]])
                            }
                        })
                        .collect();
                    Ok(json!({"version": version, "ayahs":ayahs}))
                },
            );
        }
        self.data(
            &format!("tr:{edition}:{s}:v1"),
            None,
            AQ,
            &format!("/v1/surah/{s}/{}", encode(edition)),
            |raw| {
                let entries = rows(&raw["data"]["ayahs"]);
                if entries.is_empty() {
                    return Err("Translation not available.".into());
                }
                Ok(json!(
                    entries
                        .iter()
                        .map(|v| str_at(v, "text").replace('\u{feff}', "").trim().to_owned())
                        .collect::<Vec<_>>()
                ))
            },
        )
    }
    fn everyayah(&self) -> Result<Value> {
        self.data(
            "ea-list:v1",
            Some(7 * DAY),
            EA,
            "/data/recitations.js",
            |raw| {
                if rows(&raw["ayahCount"]).len() != 114 {
                    return Err("EveryAyah metadata is incomplete.".into());
                }
                let reciters: serde_json::Map<_, _> = raw
                    .as_object()
                    .into_iter()
                    .flatten()
                    .filter_map(|(_, r)| {
                        let folder = r["subfolder"].as_str()?;
                        Some((folder.to_owned(), r["bitrate"].clone()))
                    })
                    .collect();
                Ok(json!({"counts":raw["ayahCount"],"reciters":reciters}))
            },
        )
    }
    fn reciters(&self) -> Result<Value> {
        let aq=self.data("aq-reciters:v1",Some(7*DAY),AQ,"/v1/edition?format=audio&type=versebyverse",|raw| {
            Ok(Value::Array(rows(&raw["data"]).iter().filter(|e| str_at(e,"format")=="audio").map(|e| {
                let id=str_at(e,"identifier");
                json!({"id":format!("aq:{id}"),"name":str_at(e,"englishName").replace("(Mujawwad)","").trim(),
                    "lang":e["language"],"alt":id.ends_with("-2"),"style":id.contains("mujawwad").then_some("Mujawwad"),
                    "kind":if str_at(e,"language")=="ar" {"recitation"} else {"translation"}})
            }).collect()))
        });
        let qc=self.data("qc-reciters:v1",Some(7*DAY),QC,"/api/v4/resources/recitations",|raw| {
            Ok(Value::Array(rows(&raw["recitations"]).iter().map(|e| json!({"id":format!("qc:{}",numeral(&e["id"])),
                "name":str_at(e,"reciter_name").replace('`',"'"),"style":e["style"],"kind":"recitation","lang":"ar","alt":false})).collect()))
        });
        let qul = Ok(
            json!([{"id":crate::store::QUL_YASSER,"name":"Yasser Al-Dosari",
            "kind":"recitation","lang":"ar","style":"Murattal"}]),
        );
        let mut all = combine([aq, qc, qul])?;
        for reciter in all.as_array_mut().into_iter().flatten() {
            reciter["provider"] = match str_at(reciter, "id").split(':').next() {
                Some("aq") => "AlQuran Cloud",
                Some("qc") => "Quran.com",
                _ => "Tarteel QUL",
            }
            .into();
        }
        Ok(all)
    }
    fn audio(&self, s: u16, reciter: &str) -> Result<Value> {
        if reciter == crate::store::QUL_YASSER {
            let surahs = self.surahs()?;
            let count = surahs
                .get(usize::from(s.saturating_sub(1)))
                .map_or(0, |surah| numeral(&surah["ayahs"]));
            if count == 0 {
                return Err("Surah information is unavailable.".into());
            }
            Ok(Value::Array(
                (1..=count)
                    .map(|a| {
                        json!([format!(
                            "https://audio-cdn.tarteel.ai/quran/yasserAlDosari/{s:03}{a:03}.mp3"
                        )])
                    })
                    .collect(),
            ))
        } else if let Some(id) = reciter.strip_prefix("aq:") {
            self.data(
                &format!("au:{id}:{s}:v1"),
                Some(3 * DAY),
                AQ,
                &format!("/v1/surah/{s}/{}", encode(id)),
                |raw| {
                    Ok(Value::Array(
                        rows(&raw["data"]["ayahs"])
                            .iter()
                            .map(|a| {
                                Value::Array(
                                    std::iter::once(&a["audio"])
                                        .chain(rows(&a["audioSecondary"]))
                                        .filter(|u| u.as_str().is_some())
                                        .cloned()
                                        .collect(),
                                )
                            })
                            .collect(),
                    ))
                },
            )
        } else if let Some(id) = reciter.strip_prefix("qc:") {
            self.data(
                &format!("au-qc:{id}:{s}:v2"),
                Some(3 * DAY),
                QC,
                &format!(
                    "/api/v4/recitations/{}/by_chapter/{s}?per_page=300",
                    encode(id)
                ),
                |raw| Ok(quran_com_audio(s, &raw)),
            )
        } else if let Some(folder) = reciter.strip_prefix("ea:") {
            let info = self.everyayah()?;
            if info["reciters"][folder].is_null() {
                return Err("Reciter not available.".into());
            }
            let count = numeral(&info["counts"][usize::from(s - 1)]);
            Ok(Value::Array(
                (1..=count)
                    .map(|a| {
                        json!([format!(
                            "https://everyayah.com/data/{}/{s:03}{a:03}.mp3",
                            encode(folder)
                        )])
                    })
                    .collect(),
            ))
        } else {
            Err("Unknown reciter.".into())
        }
    }
    fn search(&self, query: &str, edition: &str) -> Result<Value> {
        let (query, edition) = if is_arabic(query) {
            (strip_marks(query), "quran-simple-clean")
        } else {
            (query.to_owned(), edition)
        };
        let key = format!("search:{edition}:{}:v1", query.to_lowercase());
        let mut value = if let Some(cached) = self.get(&key, Some(DAY)) {
            cached
        } else if let Some(raw) = self.fetch(
            AQ,
            &format!("/v1/search/{}/all/{}", encode(&query), encode(edition)),
        )? {
            let matches:Vec<_>=rows(&raw["data"]["matches"]).iter().take(50).map(|v|
                json!({"s":v["surah"]["number"],"a":v["numberInSurah"],"text":str_at(v,"text").replace('\u{feff}',"")})).collect();
            let value = json!({"count":numeral(&raw["data"]["count"]).max(matches.len() as u64),"matches":matches});
            self.put(&key, &value);
            value
        } else {
            json!({"count":0,"matches":[]})
        };
        value["edition"] = edition.into();
        Ok(value)
    }
    pub fn load(&self, request: &Request) -> Result<Value> {
        match request {
            Request::Surahs => self.surahs(),
            Request::Reciters => self.reciters(),
            Request::Editions => self.editions(),
            Request::Text(s) => self.text(*s),
            Request::Translation(s, e) => self.translation(*s, e),
            Request::Audio(s, r) => self.audio(*s, r),
            Request::Search(q, e) => self.search(q, e),
        }
    }
}

fn combine<const N: usize>(results: [Result<Value>; N]) -> Result<Value> {
    let mut combined = Vec::new();
    let mut error = None;
    for result in results {
        match result {
            Ok(Value::Array(values)) => combined.extend(values),
            Err(problem) => error = Some(problem),
            _ => {}
        }
    }
    if combined.is_empty()
        && let Some(error) = error
    {
        Err(error)
    } else {
        Ok(Value::Array(combined))
    }
}

fn quran_com_audio(s: u16, raw: &Value) -> Value {
    let mut files = Vec::new();
    for file in rows(&raw["audio_files"]) {
        let Some((chapter, ayah)) = str_at(file, "verse_key").split_once(':') else {
            continue;
        };
        let Ok(ayah) = ayah.parse::<usize>() else {
            continue;
        };
        if chapter.parse::<u16>() != Ok(s) || !(1..=286).contains(&ayah) {
            continue;
        }
        let url = str_at(file, "url");
        if url.is_empty() {
            continue;
        }
        let full = if url.starts_with("//") {
            format!("https:{url}")
        } else if url.starts_with("https://") || url.starts_with("http://") {
            url.to_owned()
        } else {
            format!("https://verses.quran.com/{}", url.trim_start_matches('/'))
        };
        if files.len() < ayah {
            files.resize(ayah, Value::Null);
        }
        files[ayah - 1] = json!([full]);
    }
    Value::Array(files)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quran_com_audio_keeps_ayah_positions_when_a_file_is_missing() {
        let raw = json!({"audio_files":[
            {"verse_key":"2:3","url":"reciter/003.mp3"},
            {"verse_key":"1:2","url":"wrong.mp3"},
            {"verse_key":"2:2","url":""},
            {"verse_key":"2:1","url":"//verses.quran.com/001.mp3"},
            {"verse_key":"2:0","url":"intro.mp3"}
        ]});
        assert_eq!(
            quran_com_audio(2, &raw),
            json!([
                ["https://verses.quran.com/001.mp3"],
                null,
                ["https://verses.quran.com/reciter/003.mp3"]
            ])
        );
    }
}
