use crate::{
    App, Playback, Screen,
    api::{Request, is_arabic, numeral, rows, str_at},
    font::{SIZES, Style, fallback},
    store::{PAGE, reference},
};
use serde_json::{Value, json};

const GOLD: &str = "#C9A24B";
const PANEL: &str = "#12382D";
const TRACK: &str = "#2F5A4A";
const CREAM: &str = "#F4EBD0";
const SOFT_GOLD: &str = "#E4C77A";
const MUTED: &str = "#A8C4B8";
const INK: &str = "#1B1503";
const GREEN: &str = "#3FB950";
const BLUE: &str = "#4EA8FF";
const ROSE: &str = "#E06C9F";
const ORANGE: &str = "#F0883E";
const TEAL: &str = "#2DBBA6";
const VIOLET: &str = "#9D7CFF";
const CREDIT: &str = "Made by Dhaanis Ali";
const REVIEW: &str = "Please leave a review in Fenn's Plugins tab. It helps others find it.";
const REPEAT_LABELS: [&str; 5] = ["Off", "2×", "3×", "5×", "∞"];
const SPEED_LABELS: [&str; 4] = ["0.75×", "1×", "1.25×", "1.5×"];
const SLEEP_LABELS: [&str; 5] = ["Off", "15m", "30m", "60m", "Surah end"];
const LANGS: [(&str, &str); 10] = [
    ("en", "English"),
    ("ta", "Tamil"),
    ("ur", "Urdu"),
    ("ml", "Malayalam"),
    ("hi", "Hindi"),
    ("id", "Indonesian"),
    ("bn", "Bengali"),
    ("tr", "Turkish"),
    ("fr", "French"),
    ("ms", "Malay"),
];

macro_rules! node {($kind:expr,$($fields:tt)*)=>{json!({"type":$kind,$($fields)*})};}

fn text(label: impl AsRef<str>) -> Value {
    node!("text","text":label.as_ref())
}
fn strong(label: impl AsRef<str>) -> Value {
    node!("text","text":label.as_ref(),"bold":true)
}
fn cap(label: impl AsRef<str>, color: &str, bold: bool) -> Value {
    let mut n = node!("text","text":label.as_ref(),"size":"small","color":color);
    if bold {
        n["bold"] = true.into();
    }
    n
}
fn caption(label: impl AsRef<str>) -> Value {
    cap(label, "dim", false)
}
fn note(label: impl AsRef<str>, color: &str) -> Value {
    let label = label.as_ref();
    if is_arabic(label) {
        fallback(
            label,
            Style {
                face: "system",
                size: "small",
                role: color,
                color: [0; 3],
                width: 520,
                center: false,
            },
        )
    } else {
        node!("text","text":label,"size":"small","color":color,"wrap":true)
    }
}
fn icon(name: &str, size: u16, color: &str, fill: bool) -> Value {
    let mut n = node!("icon","icon":name,"size":size,"color":color);
    if fill {
        n["fill"] = true.into();
    }
    n
}
fn tip(mut node: Value, label: &str) -> Value {
    if !label.is_empty() {
        node["tooltip"] = label.into();
    }
    node
}
fn btn(id: &str, label: &str, glyph: &str, primary: bool, wide: bool) -> Value {
    let mut n = node!("button","id":id,"icon":glyph);
    if !label.is_empty() {
        n["label"] = label.into();
    }
    if primary {
        n["primary"] = true.into();
    }
    if wide {
        n["width"] = 0.into();
    }
    n
}
fn input(id: &str, value: &str, hint: &str, width: u16, live: bool) -> Value {
    let mut n = node!("input","id":id,"value":value,"hint":hint,"width":width);
    if live {
        n["live"] = true.into();
    }
    n
}
fn spacer() -> Value {
    json!({"type":"spacer"})
}
fn space(size: u16) -> Value {
    node!("spacer","size":size)
}
fn divider() -> Value {
    json!({"type":"divider"})
}
fn row(children: Vec<Value>, gap: u16) -> Value {
    node!("row","children":children,"gap":gap,"align":"center")
}
fn line(mut left: Vec<Value>, right: Vec<Value>, gap: u16) -> Value {
    left.push(spacer());
    left.extend(right.into_iter().filter(|value| !value.is_null()));
    row(left, gap)
}
fn col(children: Vec<Value>, gap: u16) -> Value {
    node!("column","children":children,"gap":gap)
}
fn align(mut value: Value, name: &str) -> Value {
    value["align"] = name.into();
    value
}
fn justify(mut value: Value, name: &str) -> Value {
    value["justify"] = name.into();
    value
}
fn card(children: Vec<Value>, gap: u16, padding: u16) -> Value {
    let items = children
        .into_iter()
        .filter(|child| !child.is_null())
        .collect::<Vec<_>>();
    node!("card","children":items,"gap":gap,"padding":padding)
}
fn grid(columns: usize, children: Vec<Value>, gap: u16) -> Value {
    node!("grid","columns":columns,"children":children,"gap":gap)
}
fn list(items: Vec<Value>) -> Value {
    node!("list","items":items)
}
fn item(id: impl AsRef<str>, label: impl AsRef<str>, subtitle: &str, glyph: &str) -> Value {
    let mut v = json!({"id":id.as_ref(),"title":label.as_ref()});
    if !subtitle.is_empty() {
        v["subtitle"] = subtitle.into();
    }
    if !glyph.is_empty() {
        v["icon"] = glyph.into();
    }
    v
}
fn progress(value: f64) -> Value {
    node!("progress","value":value,"color":"accent")
}
fn ring(value: f64, size: u16, color: &str, label: &str) -> Value {
    node!("ring","value":value,"size":size,"color":color,"label":label)
}
fn toggle(id: &str, value: bool) -> Value {
    node!("toggle","id":id,"value":value)
}
fn slider(value: f64) -> Value {
    node!("slider","id":"set:volume","value":(value*100.).round()/100.,"min":0,"max":1,"step":0.05)
}
fn canvas(size: u16, width: u16, shapes: Vec<Value>) -> Value {
    node!("canvas","width":width,"height":size,"shapes":shapes)
}
fn glyph(x: f64, y: f64, icon: &str, size: u16, color: &str, fill: bool) -> Value {
    let mut n = node!("icon","x":x,"y":y,"icon":icon,"size":size,"color":color);
    if fill {
        n["fill"] = true.into();
    }
    n
}
fn mmss(ms: u64) -> String {
    format!("{}:{:02}", ms / 60000, (ms / 1000) % 60)
}
fn words(name: &str, detail: &str, gap: u16) -> Value {
    let mut nodes = vec![strong(name)];
    if !detail.is_empty() {
        nodes.push(caption(detail));
    }
    col(nodes, gap)
}
fn duration_label(t: f64) -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs_f64();
    let seconds = (now - t).max(0.) as u64;
    if seconds < 90 {
        "just now".into()
    } else if seconds < 3600 {
        format!("{} min ago", seconds / 60)
    } else if seconds < 86400 {
        format!("{} h ago", seconds / 3600)
    } else {
        format!("{} days ago", seconds / 86400)
    }
}
fn paragraphs(value: &Value, color: &str) -> Vec<Value> {
    let parts = if value.is_array() {
        rows(value).iter().collect::<Vec<_>>()
    } else {
        vec![value]
    };
    parts
        .into_iter()
        .enumerate()
        .flat_map(|(i, v)| {
            let color = if i == 0 { color } else { "faint" };
            v.as_str()
                .unwrap_or("")
                .lines()
                .filter(|s| !s.trim().is_empty())
                .map(move |s| {
                    let count = s.chars().filter(|c| c.is_alphabetic()).count();
                    let arabic = s
                        .chars()
                        .filter(|c| c.is_alphabetic() && ('\u{0600}'..='\u{06ff}').contains(c))
                        .count();
                    if arabic * 2 < count {
                        node!("text","text":s,"size":"small","color":color,"wrap":true)
                    } else {
                        note(s, color)
                    }
                })
        })
        .collect()
}

impl App {
    fn tint<'a>(&'a self, color: &'a str) -> &'a str {
        if color.is_empty() || color == "accent" {
            self.accent
                .get(..7)
                .filter(|x| parse_color(x).is_some())
                .unwrap_or("#7C5CFF")
        } else {
            color
        }
    }
    fn ink(&self, role: &str) -> [u8; 3] {
        match (role, self.dark) {
            ("accent", true) => [228, 199, 122],
            ("accent", false) => [122, 90, 20],
            ("dim", true) => [163, 163, 163],
            ("dim", false) => [94, 94, 94],
            ("faint", true) => [122, 122, 122],
            ("faint", false) => [138, 138, 138],
            (_, true) => [237, 237, 237],
            _ => [27, 27, 27],
        }
    }
    fn arabic(&self, value: &str, size: &str, color: &str, width: u32, center: bool) -> Value {
        let result = self.fonts.borrow_mut().node(
            value,
            Style {
                face: &self.store.settings.arabic_font,
                size,
                role: color,
                color: self.ink(color),
                width,
                center,
            },
        );
        if width > 0 && result["type"] == "image" {
            node!("column","children":[result],"align":if center{"center"}else{"end"})
        } else {
            result
        }
    }
    fn arabic_name(&self, value: &str, size: &str, color: &str) -> Value {
        self.arabic(value, size, color, 0, false)
    }
    fn badge(&self, name: &str, color: &str, size: u16, fill: bool) -> Value {
        let color = if color == ORANGE { ORANGE } else { self.gold() };
        let r = f64::from(size) / 2.;
        let mut shapes = star(r, r, r, &format!("{color}26")).to_vec();
        // These two turn into blobs when filled.
        let fill = fill && !matches!(name, "info" | "list-bullets");
        shapes.push(glyph(
            r,
            r,
            name,
            (f64::from(size) * 0.58) as u16,
            color,
            fill,
        ));
        canvas(size, size, shapes)
    }
    /// Darker on the light theme, so it stays readable on the page.
    fn gold(&self) -> &'static str {
        if self.dark { GOLD } else { "#8A6616" }
    }
    fn ayah_badge(&self, a: u16, active: bool, sajda: bool) -> Value {
        let accent = self.gold();
        let mut circle = node!("circle","x":15,"y":15,"r":14,"fill":if active{accent.to_owned()}else{format!("{accent}24")},"width":1.2);
        if !active {
            circle["stroke"] = format!("{accent}80").into();
        }
        let mut shapes = vec![
            circle,
            node!("text","x":15,"y":15,"text":a.to_string(),"size":if a<100{11}else{9},
            "color":if active{"#FFFFFF"}else{accent},"anchor":"center","bold":true),
        ];
        if sajda {
            shapes.push(node!("circle","x":26,"y":4,"r":3.5,"fill":ORANGE));
        }
        canvas(30, 30, shapes)
    }
    fn fav_star(&self, s: u16, favourite: bool) -> Value {
        let mut n = canvas(
            28,
            28,
            vec![
                node!("circle","x":14,"y":14,"r":14,"fill":if self.dark{"#FFFFFF14"}else{"#00000012"}),
                glyph(
                    14.,
                    14.,
                    "star",
                    18,
                    if favourite { "yellow" } else { "dim" },
                    favourite,
                ),
            ],
        );
        n["id"] = format!("fav:{s}").into();
        tip(
            n,
            if favourite {
                "Favourite · click to remove"
            } else {
                "Add to favourites"
            },
        )
    }
    fn section(&self, name: &str, glyph: &str, count: Option<usize>) -> Value {
        let mut n = Vec::new();
        if !glyph.is_empty() {
            n.push(self.badge(glyph, section_color(glyph), 24, true));
        }
        n.push(strong(name));
        if let Some(count) = count {
            n.push(cap(count.to_string(), "faint", false));
        }
        line(n, vec![], 8)
    }
    fn page_canvas(&self) -> f64 {
        self.page_width.max(300.) - 4.
    }
    /// The manuscript panel: a gold frame, a star medallion and up to three lines.
    /// Canvas words never wrap, so no ayah or translation text goes here.
    fn hero(
        &self,
        w: f64,
        mark: (&str, &str),
        eyebrow: &str,
        name: &str,
        detail: &str,
        progress: Option<f64>,
    ) -> Value {
        let (glyph, arabic) = mark;
        let h = if progress.is_some() { 108. } else { 96. };
        let mut shapes = vec![
            rect(0., 0., w, h, 12., PANEL),
            node!("rect","x":6,"y":6,"w":w - 12.,"h":h - 12.,"radius":8,"stroke":GOLD,"width":1),
        ];
        shapes.extend(star(38., 46., 24., GOLD));
        shapes.push(circle(38., 46., 14., PANEL));
        shapes.push(node!("icon","x":38,"y":46,"icon":glyph,"size":16,"color":CREAM,"fill":true));
        // The Arabic name sits on the right and the words stop before it.
        let side = if arabic.is_empty() {
            16.
        } else if w > 400. {
            190.
        } else {
            92.
        };
        let room = ((w - 72. - side) / 6.5) as usize;
        shapes.extend([
            words_on(72., 25., &clip(eyebrow, room), 11, SOFT_GOLD, false),
            words_on(72., 46., &clip(name, room * 7 / 10), 19, CREAM, true),
            words_on(72., 67., &clip(detail, room), 12, MUTED, false),
        ]);
        if !arabic.is_empty() {
            let size = if w > 400. { 30 } else { 21 };
            shapes.push(node!("text","x":w - 18.,"y":46,"text":arabic,"size":size,"color":SOFT_GOLD,"anchor":"end"));
        }
        if let Some(done) = progress {
            let bar = w - 36.;
            shapes.push(rect(18., h - 20., bar, 4., 2., TRACK));
            if done > 0. {
                let part = (bar * done.min(1.)).max(4.);
                shapes.push(rect(18., h - 20., part, 4., 2., GOLD));
            }
        }
        node!("canvas","width":w,"height":h,"shapes":shapes)
    }
    /// A button in gold, because Fenn's own buttons only come in the theme's accent.
    fn gold_button(&self, id: &str, w: f64, label: &str, glyph: &str, primary: bool) -> Value {
        let ink = if primary { INK } else { SOFT_GOLD };
        let mut face = rect(1., 1., w - 2., 32., 9., if primary { GOLD } else { PANEL });
        face["stroke"] = GOLD.into();
        face["width"] = 1.into();
        let half = label.chars().count() as f64 * 3.3;
        let mut text = words_on(w / 2. + 10., 17., label, 13, ink, true);
        text["anchor"] = "center".into();
        node!("canvas","id":id,"width":w,"height":34,"shapes":[
            face,
            node!("icon","x":w / 2. - half - 4.,"y":17,"icon":glyph,"size":15,"color":ink,"fill":true),
            text,
        ])
    }
    /// A clickable surah band: number in a star, name, and the Arabic name on the right.
    fn surah_band(&self, id: &str, w: f64, n: u64, names: (&str, &str, &str), on: bool) -> Value {
        let (name, detail, arabic) = names;
        let h = if detail.is_empty() { 46. } else { 50. };
        let mut face = rect(1., 1., w - 2., h - 2., 10., PANEL);
        if on {
            face["stroke"] = GOLD.into();
            face["width"] = 1.5.into();
        }
        let mut shapes = vec![face];
        let mid = h / 2.;
        shapes.extend(star(24., mid, 16., GOLD));
        shapes.push(circle(24., mid, 10., PANEL));
        let mut number = words_on(24., mid, &n.to_string(), 10, CREAM, true);
        number["anchor"] = "center".into();
        shapes.push(number);
        // A third-width tile has no room for both names.
        let wide = w > 300.;
        let room = ((w - if wide { 130. } else { 52. }) / 7.) as usize;
        if detail.is_empty() {
            shapes.push(words_on(46., mid, &clip(name, room), 13, CREAM, true));
        } else {
            shapes.push(words_on(48., 17., &clip(name, room), 13, CREAM, true));
            shapes.push(words_on(48., 34., &clip(detail, room), 11, MUTED, false));
        }
        if wide {
            shapes.push(node!("text","x":w - 12.,"y":mid,"text":arabic,"size":19,"color":SOFT_GOLD,"anchor":"end"));
        }
        node!("canvas","id":id,"width":w,"height":h,"shapes":shapes)
    }
    /// Fenn has no select: a row showing the value, with the choices listed under it while open.
    #[allow(clippy::too_many_arguments)]
    fn dropdown(
        &self,
        id: &str,
        name: &str,
        detail: &str,
        options: &[&str],
        selected: usize,
        glyph: &str,
        color: &str,
    ) -> Vec<Value> {
        let current = options.get(selected).copied().unwrap_or("");
        let button = btn(&format!("dd:{id}"), current, "caret-up-down", false, false);
        let mut nodes = vec![self.setting_row(name, detail, Some(button), glyph, color)];
        if self.open == id {
            nodes.push(list(
                options
                    .iter()
                    .enumerate()
                    .map(|(i, option)| {
                        let chosen = i == selected;
                        let mut choice = item(
                            format!("pick:{id}:{i}"),
                            *option,
                            "",
                            if chosen { "check-circle" } else { glyph },
                        );
                        if chosen {
                            choice["selected"] = true.into();
                        }
                        choice
                    })
                    .collect(),
            ));
        }
        nodes
    }
    fn header(
        &self,
        name: &str,
        subtitle: &str,
        glyph: &str,
        back: bool,
        right: Vec<Value>,
    ) -> Value {
        let sky = self.hero(
            self.page_canvas(),
            (glyph, ""),
            "Quran",
            name,
            subtitle,
            None,
        );
        let mut left = vec![];
        if back {
            left.push(tip(btn("nav:back", "", "caret-left", false, false), "Back"));
        }
        if left.is_empty() && right.is_empty() {
            return sky;
        }
        col(vec![sky, line(left, right, 10)], 8)
    }
    fn setting_row(
        &self,
        name: &str,
        detail: &str,
        control: Option<Value>,
        glyph: &str,
        color: &str,
    ) -> Value {
        let mut body = vec![text(name)];
        if !detail.is_empty() {
            body.push(caption(detail));
        }
        let mut leading = vec![];
        if !glyph.is_empty() {
            leading.push(self.badge(glyph, color, 26, true));
        }
        leading.push(col(body, 0));
        line(leading, control.into_iter().collect(), 10)
    }
    fn empty(&self, glyph: &str, title: &str, detail: &str) -> Value {
        card(
            vec![align(
                col(
                    vec![
                        space(4),
                        self.badge(glyph, section_color(glyph), 44, true),
                        strong(title),
                        caption(detail),
                        space(4),
                    ],
                    6,
                ),
                "center",
            )],
            8,
            14,
        )
    }
    fn banner(&self, glyph: &str, title: &str, detail: &str, action: Value) -> Value {
        card(
            vec![
                line(
                    vec![self.badge(glyph, ORANGE, 28, true), strong(title)],
                    vec![],
                    10,
                ),
                note(detail, "dim"),
                line(vec![action], vec![], 8),
            ],
            8,
            12,
        )
    }
    fn loading(&self, label: &str) -> Value {
        card(
            vec![line(
                vec![
                    self.badge("circle-notch", "", 28, false),
                    node!("text","text":label,"color":"dim"),
                ],
                vec![],
                10,
            )],
            8,
            12,
        )
    }
    fn ref_label(&self) -> String {
        if self.player.basmala {
            return "Bismillah".into();
        }
        self.player
            .verse
            .map_or_else(|| "Quran".into(), |[s, a]| format!("{s}:{a}"))
    }
    fn chapter_progress(&self) -> f64 {
        let [s, a] = self.player.verse.unwrap_or(self.reader);
        (1000. * (f64::from(a - u16::from(self.player.basmala)) / f64::from(self.count(s).max(1))))
            .clamp(0., 1000.)
            .round_ties_even()
            / 1000.
    }
    fn progress_ring(&self, frac: f64, icon: &str, size: u16, color: &str) -> Value {
        let color = self.tint(color);
        let r = f64::from(size) / 2.;
        let mut shapes = vec![
            node!("circle","x":r,"y":r,"r":r-1.,"fill":format!("{color}26")),
            node!("circle","x":r,"y":r,"r":r-3.,"stroke":format!("{color}40"),"width":3),
        ];
        if frac > 0. {
            let end = (360. * frac.min(1.)).round_ties_even().max(6.);
            let t = end.to_radians();
            shapes.push(
                node!("arc","x":r,"y":r,"r":r-3.,"start":0,"end":end,"color":color,"width":3),
            );
            shapes.push(node!("circle","x":((r+(r-3.)*t.sin())*10.).round()/10.,
                "y":((r-(r-3.)*t.cos())*10.).round()/10.,"r":3.2,"fill":color));
        }
        shapes.push(glyph(
            r,
            r,
            icon,
            (f64::from(size) * 0.42) as u16,
            color,
            true,
        ));
        canvas(size, size, shapes)
    }
    fn state_label(&self) -> &'static str {
        match self.player.state {
            Playback::Playing => "Playing",
            Playback::Loading => "Loading",
            Playback::Paused => "Paused",
            _ => "Stopped",
        }
    }
    fn state_icon(&self) -> &'static str {
        match self.player.state {
            Playback::Playing => "speaker-high",
            Playback::Loading => "circle-notch",
            Playback::Paused => "pause",
            _ => "warning",
        }
    }
    fn live(&self) -> bool {
        self.player.verse.is_some() && self.player.state != Playback::Idle
    }
    fn playing(&self) -> bool {
        matches!(self.player.state, Playback::Playing | Playback::Loading)
    }
    fn where_(&self, s: u16, a: u16) -> String {
        if self.player.basmala {
            "Bismillah".into()
        } else if self.count(s) == 0 {
            format!("Ayah {a}")
        } else {
            format!("Ayah {a} of {}", self.count(s))
        }
    }
    fn sleep_label(&self) -> String {
        match (self.sleep, self.sleep_at) {
            (4, _) => "Sleep at surah end".into(),
            (_, Some(at)) => format!(
                "Sleep in {}m",
                at.saturating_duration_since(std::time::Instant::now())
                    .as_secs()
                    / 60
                    + 1
            ),
            _ => String::new(),
        }
    }
    fn known_reciter(&self, id: &str) -> Option<&Value> {
        self.data(&Request::Reciters)
            .and_then(|values| rows(values).iter().find(|r| str_at(r, "id") == id))
    }
    fn narrator(&self, id: &str) -> String {
        let Some(reciter) = self.known_reciter(id) else {
            return "Reciter".into();
        };
        let mut name = str_at(reciter, "name").to_owned();
        let style = str_at(reciter, "style");
        if !style.is_empty() {
            name.push_str(&format!(" ({style})"));
        }
        if reciter["alt"].as_bool() == Some(true) {
            name.push_str(" · alt.");
        }
        name
    }
    fn player_button(&self, label: bool, wide: bool, keyboard: bool) -> Value {
        let (id, name, glyph) = match self.player.state {
            Playback::Error => ("pl:retry", "Retry", "arrow-clockwise"),
            Playback::Playing | Playback::Loading => ("pl:toggle", "Pause", "pause"),
            _ => ("pl:toggle", "Play", "play"),
        };
        let tooltip = if keyboard && name != "Retry" {
            format!("{name} (Space)")
        } else {
            name.into()
        };
        tip(
            btn(id, if label { name } else { "" }, glyph, true, wide),
            &tooltip,
        )
    }
    fn ring_button(&self) -> Value {
        let (glyph, action, help, color) = match self.player.state {
            Playback::Error => ("arrow-clockwise", "retry", "Retry", ORANGE),
            Playback::Loading => ("circle-notch", "toggle", "Loading… click to pause", ""),
            Playback::Playing => ("pause", "toggle", "Pause (Space)", ""),
            _ => ("play", "toggle", "Play (Space)", ""),
        };
        let mut n = self.progress_ring(self.player.progress(), glyph, 44, color);
        n["id"] = format!("plring:{action}").into();
        tip(n, help)
    }
    fn ref_chip(&self, label: &str) -> Value {
        let color = self.tint("");
        let width = 14 + 7 * label.chars().count() as u16;
        canvas(
            22,
            width,
            vec![
                node!("rect","x":0,"y":0,"w":width,"h":22,"fill":format!("{color}2E"),"radius":11),
                node!("text","x":f64::from(width)/2.,"y":11,"text":label,"size":11,"color":color,"anchor":"center","bold":true),
            ],
        )
    }
    fn player_controls(&self, id: &str, label: &str, glyph: &str) -> Value {
        let has_len = self.player.length > 0;
        let left = if has_len {
            mmss(self.player.position)
        } else {
            match self.player.state {
                Playback::Loading => "Loading…",
                Playback::Paused => "Paused",
                Playback::Error => "Stopped",
                _ => "Playing",
            }
            .into()
        };
        let right = if has_len {
            mmss(self.player.length)
        } else {
            String::new()
        };
        col(
            vec![
                progress(self.player.progress()),
                line(vec![caption(left)], vec![caption(right)], 8),
                grid(
                    3,
                    vec![
                        tip(
                            btn("pl:prev", "", "skip-back", false, true),
                            "Previous ayah (Left)",
                        ),
                        self.player_button(true, true, true),
                        tip(
                            btn("pl:next", "", "skip-forward", false, true),
                            "Next ayah (Right)",
                        ),
                    ],
                    8,
                ),
                line(
                    vec![tip(
                        btn("pl:stop", "Stop", "stop", false, false),
                        "Stop and release audio",
                    )],
                    vec![tip(
                        btn(id, label, glyph, false, false),
                        if label == "Read" {
                            "Open in reading mode"
                        } else {
                            "Open Quran"
                        },
                    )],
                    8,
                ),
            ],
            8,
        )
    }
    fn mini_player(&self) -> Option<Value> {
        let [s, a] = self.player.verse?;
        let mut pieces = vec![];
        if self.player.state != Playback::Playing {
            pieces.push(
                if self.player.state == Playback::Loading {
                    "Loading…"
                } else {
                    self.state_label()
                }
                .to_owned(),
            );
        }
        pieces.push(self.where_(s, a));
        if let Some(reciter) = self.known_reciter(&self.player.reciter) {
            pieces.push(str_at(reciter, "name").into());
        }
        let sleep = self.sleep_label();
        if !sleep.is_empty() {
            pieces.push(sleep);
        }
        if self.player.loop_range
            && let Some([lo, hi]) = self.player.range
        {
            pieces.push(format!("Loop {lo}–{hi}"));
        }
        let detail = if self.player.state == Playback::Error {
            self.player
                .error
                .clone()
                .unwrap_or_else(|| "Playback stopped".into())
        } else {
            pieces.join(" · ")
        };
        let mut name = strong(self.name(s));
        name["wrap"] = false.into();
        let mut right = vec![self.ref_chip(&self.ref_label())];
        if let Some(meta) = self.surah(s) {
            right.push(self.arabic_name(str_at(meta, "ar"), "body", "accent"));
        }
        right.extend([
            tip(
                btn("pl:prev", "", "skip-back", false, false),
                "Previous ayah",
            ),
            tip(
                btn("pl:next", "", "skip-forward", false, false),
                "Next ayah",
            ),
            tip(
                btn("nav:listen", "", "headphones", false, false),
                "Listening mode",
            ),
        ]);
        Some(card(
            vec![line(
                vec![
                    self.ring_button(),
                    col(
                        vec![
                            name,
                            cap(
                                detail,
                                if self.player.state == Playback::Error {
                                    "orange"
                                } else {
                                    "dim"
                                },
                                false,
                            ),
                        ],
                        1,
                    ),
                ],
                right,
                10,
            )],
            0,
            8,
        ))
    }

    fn surah_item(&self, s: &Value, prefix: &str, selected: bool) -> Value {
        let n = numeral(&s["n"]);
        let detail = format!(
            "{} · {} ayahs · {}",
            str_at(s, "meaning"),
            numeral(&s["ayahs"]),
            str_at(s, "place")
        );
        self.surah_band(
            &format!("{prefix}:{n}"),
            self.page_canvas(),
            n,
            (str_at(s, "en"), &detail, str_at(s, "ar")),
            selected,
        )
    }
    fn home(&self) -> Vec<Value> {
        let q = self.home_query.trim();
        let clear = if q.is_empty() {
            vec![]
        } else {
            vec![tip(btn("hq:clear", "", "x", false, false), "Clear")]
        };
        let mut blocks = vec![line(
            vec![input(
                "hq",
                &self.home_query,
                "Search a surah, 2:255 or any word",
                if q.is_empty() { 562 } else { 528 },
                true,
            )],
            clear,
            6,
        )];
        if let Some(err) = self.errors.get(&Request::Surahs) {
            blocks.push(self.banner(
                "wifi-slash",
                "Couldn't load the surah list",
                err,
                btn("retry:surahs", "Retry", "arrow-clockwise", false, false),
            ));
            return blocks;
        }
        let Some(surahs) = self.data(&Request::Surahs) else {
            blocks.push(self.loading("Loading the surah list…"));
            return blocks;
        };
        if !q.is_empty() {
            blocks.extend(self.home_results(q));
            return blocks;
        }
        let mut starts = vec![];
        if let Some([s, a]) = self.player.verse {
            let state = match self.player.state {
                Playback::Playing => "playing now",
                Playback::Loading => "loading",
                Playback::Paused => "paused",
                _ => "stopped",
            };
            starts.push((
                "book-open-text",
                "",
                "Read along",
                format!("{} · Ayah {a} · {state}", self.name(s)),
                btn(&format!("go:{s}:{a}"), "Read", "book-open", true, true),
            ));
        } else if let Some([s, a]) = self.store.library.last_read {
            starts.push((
                "book-open-text",
                "",
                "Continue reading",
                format!("{} · Ayah {a}", self.name(s)),
                btn(&format!("go:{s}:{a}"), "Read", "book-open", true, true),
            ));
        }
        if self.player.verse.is_none()
            && let Some(ses) = &self.store.library.session
        {
            starts.push((
                "headphones",
                GREEN,
                "Resume listening",
                format!("{} · Ayah {}", self.name(ses.s), ses.a),
                btn("resume", "Play", "play", starts.is_empty(), true),
            ));
        }
        let w = self.page_canvas();
        if starts.is_empty() {
            blocks.push(self.hero(
                w,
                ("book-open-text", ""),
                "Assalamu alaikum",
                "The Holy Quran",
                "Pick a surah to read or listen to",
                None,
            ));
        } else {
            let (glyph, _, eyebrow, detail, _) = &starts[0];
            let (name, place) = detail.split_once(" · ").unwrap_or((detail, ""));
            let progress = self.player.verse.map(|_| self.chapter_progress());
            let s = self
                .player
                .verse
                .map(|v| v[0])
                .or(self.store.library.last_read.map(|v| v[0]))
                .or(self.store.library.session.as_ref().map(|r| r.s));
            let arabic = s
                .and_then(|s| self.surah(s))
                .map_or("", |m| str_at(m, "ar"));
            blocks.push(self.hero(w, (glyph, arabic), eyebrow, name, place, progress));
            let each = (w - 8. * (starts.len() - 1) as f64) / starts.len() as f64;
            let buttons: Vec<_> = starts
                .iter()
                .enumerate()
                .map(|(i, (glyph, _, what, detail, button))| {
                    let id = button["id"].as_str().unwrap_or("");
                    tip(
                        self.gold_button(id, each, what, glyph, i == 0),
                        &format!("{what} · {detail}"),
                    )
                })
                .collect();
            blocks.push(grid(buttons.len(), buttons, 8));
        }
        blocks.push(self.section("Quick open", "lightning", None));
        let third = (self.page_canvas() - 12.) / 3.;
        blocks.push(grid(
            3,
            [1, 18, 36, 55, 56, 67]
                .iter()
                .map(|&s| {
                    let arabic = self.surah(s).map_or("", |m| str_at(m, "ar"));
                    tip(
                        self.surah_band(
                            &format!("qs:{s}"),
                            third,
                            s.into(),
                            (&self.name(s), "", arabic),
                            false,
                        ),
                        &format!("Surah {s}"),
                    )
                })
                .collect(),
            6,
        ));
        let favourites: Vec<_> = self
            .store
            .library
            .fav_surahs
            .iter()
            .filter_map(|&s| self.surah(s))
            .map(|s| self.surah_item(s, "fs", false))
            .collect();
        if !favourites.is_empty() {
            blocks.push(self.section("Favourites", "star", Some(favourites.len())));
            blocks.push(col(favourites, 6));
        }
        let surahs = rows(surahs);
        blocks.push(self.section("All surahs", "list-bullets", Some(surahs.len())));
        blocks.push(col(
            surahs
                .iter()
                .map(|s| self.surah_item(s, "s", numeral(&s["n"]) == u64::from(self.reader[0])))
                .collect(),
            6,
        ));
        blocks.push(note(format!("{CREDIT} · Enjoying it? {REVIEW}"), "faint"));
        blocks
    }
    fn reference_item(&self, q: &str, home: bool) -> Option<Value> {
        let [s, a] = self.parse_verse(q)?;
        let numbered = q
            .trim()
            .split(|c: char| c == ':' || c == '.' || c.is_whitespace())
            .filter(|part| !part.is_empty())
            .count()
            > 1;
        let label = if numbered {
            if home {
                format!("Go to {}, ayah {a}", self.name(s))
            } else {
                format!("Go to {} {s}:{a}", self.name(s))
            }
        } else {
            format!("Open {}", self.name(s))
        };
        Some(list(vec![item(
            format!("go:{s}:{a}"),
            label,
            "",
            "arrow-right",
        )]))
    }
    fn home_results(&self, q: &str) -> Vec<Value> {
        let mut blocks = vec![];
        let reference = self.reference_item(q, true);
        let has_reference = reference.is_some();
        blocks.extend(reference);
        let names: Vec<_> = self
            .find_surahs(q)
            .into_iter()
            .take(12)
            .map(|s| self.surah_item(s, "s", false))
            .collect();
        if !names.is_empty() {
            blocks.extend([self.section("Surahs", "list-bullets", None), col(names, 6)]);
        }
        if q.chars().count() >= 2 && !has_reference {
            blocks.push(list(vec![item(
                "hq:search",
                format!("Search the Quran for “{q}”"),
                "Arabic words, or words in your translation · Enter",
                "magnifying-glass",
            )]));
        }
        if blocks.is_empty() {
            blocks.push(note("Type a little more…", "dim"));
        }
        blocks
    }
    fn arabic_of(&self, s: u16) -> &str {
        self.surah(s).map_or("", |m| str_at(m, "ar"))
    }
    fn chapter_title(&self, s: u16) -> String {
        self.surah(s)
            .map_or_else(|| self.name(s), |_| format!("{s}. {}", self.name(s)))
    }
    fn chapter_arabic(&self, s: u16, size: &str, color: &str) -> Value {
        self.surah(s).map_or(Value::Null, |v| {
            self.arabic_name(str_at(v, "ar"), size, color)
        })
    }
    fn arabic_size(&self) -> &'static str {
        SIZES[self.store.settings.arabic_size]
    }
    fn basmala(&self, size: &str, color: &str, width: u32) -> Option<Value> {
        let first = self.data(&Request::Text(1))?["ayahs"][0].as_str()?;
        Some(self.arabic(first, size, color, width, true))
    }
    fn ayah(&self, s: u16, a: u16) -> Option<&str> {
        rows(&self.data(&Request::Text(s))?["ayahs"])
            .get(usize::from(a.checked_sub(1)?))?
            .as_str()
    }
    fn edition_name(&self, id: &str) -> String {
        self.data(&Request::Editions)
            .and_then(|v| rows(v).iter().find(|v| str_at(v, "id") == id))
            .map_or(id, |v| str_at(v, "name"))
            .to_owned()
    }
    fn translations_for(&self, s: u16, a: u16, color: &str) -> Vec<Value> {
        if !self.store.settings.show_translation {
            return vec![];
        }
        self.store
            .settings
            .translations
            .iter()
            .filter_map(|id| self.data(&Request::Translation(s, id.clone())))
            .filter_map(|t| {
                rows(if t.is_array() { t } else { &t["ayahs"] }).get(usize::from(a - 1))
            })
            .flat_map(|v| paragraphs(v, color))
            .collect()
    }
    fn translation_credits(&self, s: u16) -> Vec<String> {
        if !self.store.settings.show_translation {
            return vec![];
        }
        self.store
            .settings
            .translations
            .iter()
            .filter(|id| id.starts_with("qe:"))
            .filter_map(|id| {
                let version = &self.data(&Request::Translation(s, id.clone()))?["version"];
                (!version.is_null()).then(|| {
                    format!(
                        "Source: QuranEnc.com · {} · {}",
                        self.edition_name(id),
                        format_args!(
                            "version {}",
                            version
                                .as_str()
                                .map_or_else(|| version.to_string(), str::to_owned)
                        )
                    )
                })
            })
            .collect()
    }
    fn retry_banner(&self, label: &str, request: &Request, id: &str) -> Option<Value> {
        self.errors.get(request).map(|err| {
            self.banner(
                "wifi-slash",
                label,
                err,
                btn(id, "Retry", "arrow-clockwise", false, false),
            )
        })
    }
    /// One emerald row while the surah is reciting, so the ayahs keep their room.
    fn reciting_header(&self, s: u16, fav: bool) -> Value {
        let square = |id: &str, name: &str, filled: bool| {
            let mut face = rect(1., 1., 38., 48., 10., PANEL);
            face["stroke"] = GOLD.into();
            face["width"] = 1.into();
            node!("canvas","id":id,"width":40,"height":50,"shapes":[
                face,
                node!("icon","x":20,"y":25,"icon":name,"size":18,"color":SOFT_GOLD,"fill":filled),
            ])
        };
        let detail = self.surah(s).map_or_else(String::new, |m| {
            format!("{} · {} ayahs", str_at(m, "meaning"), numeral(&m["ayahs"]))
        });
        // A row without a spacer stretches to the page height and hides the ayahs.
        line(
            vec![
                tip(square("nav:back", "caret-left", false), "Back"),
                self.surah_band(
                    "reciting",
                    self.page_canvas() - 92.,
                    s.into(),
                    (&self.name(s), &detail, self.arabic_of(s)),
                    true,
                ),
                tip(
                    square(&format!("fav:{s}"), "star", fav),
                    if fav {
                        "Remove from favourites"
                    } else {
                        "Add to favourites"
                    },
                ),
            ],
            vec![],
            6,
        )
    }
    fn reader_hero(&self, s: u16) -> Value {
        let fav = self.store.library.fav_surahs.contains(&s);
        let compact = self.player.verse.is_some_and(|v| v[0] == s);
        let meta = self.surah(s);
        if compact {
            return self.reciting_header(s, fav);
        }
        let place = meta.map_or("", |m| str_at(m, "place"));
        let detail = meta.map_or_else(String::new, |m| {
            format!("{} · {} ayahs", str_at(m, "meaning"), m["ayahs"])
        });
        col(
            vec![
                self.hero(
                    self.page_canvas(),
                    ("book-open-text", meta.map_or("", |m| str_at(m, "ar"))),
                    place,
                    &self.chapter_title(s),
                    &detail,
                    None,
                ),
                line(
                    vec![
                        tip(btn("nav:back", "", "caret-left", false, false), "Back"),
                        self.fav_star(s, fav),
                    ],
                    vec![tip(
                        self.gold_button("pl:surah", 140., "Play surah", "play", true),
                        "Listen to the whole surah",
                    )],
                    8,
                ),
            ],
            8,
        )
    }
    fn reader_footer(&self, s: u16, start: u16, end: u16, total: u16, data: &Value) -> Value {
        let ratio = f64::from(end) / f64::from(total);
        let done = end == total;
        let label = if done {
            format!("End of {}", self.name(s))
        } else {
            format!("Ayahs {start}–{end}")
        };
        let detail = if done {
            format!("All {total} ayahs")
        } else {
            format!("of {total} · {} more", total - end)
        };
        let mut kids = vec![
            line(
                vec![
                    self.badge(
                        if done { "check-circle" } else { "book-open" },
                        if done { GREEN } else { BLUE },
                        30,
                        true,
                    ),
                    words(&label, &detail, 0),
                ],
                if done {
                    vec![]
                } else {
                    vec![cap(
                        format!("{}%", (ratio * 100.).round_ties_even()),
                        "accent",
                        true,
                    )]
                },
                10,
            ),
            progress(ratio),
        ];
        let mut nav = vec![];
        if start > 1 {
            nav.push(tip(
                btn("page:prev", "Previous", "caret-left", false, true),
                "Previous ayahs",
            ));
        } else if s > 1 && done {
            nav.push(tip(
                btn(
                    &format!("s:{}", s - 1),
                    &self.name(s - 1),
                    "arrow-left",
                    false,
                    true,
                ),
                "Previous surah",
            ));
        }
        if !done {
            nav.push(tip(
                btn("page:next", "Next ayahs", "caret-right", true, true),
                &format!("Ayahs {}–{}", end + 1, total.min(end + PAGE)),
            ));
        } else if s < 114 {
            nav.push(tip(
                btn(
                    &format!("s:{}", s + 1),
                    &format!("Next: {}", self.name(s + 1)),
                    "arrow-right",
                    true,
                    true,
                ),
                &format!("Surah {}", s + 1),
            ));
        }
        if !nav.is_empty() {
            kids.push(grid(nav.len(), nav, 8));
        }
        let mut sources = vec![format!(
            "Arabic: {}",
            data["source"].as_str().unwrap_or("Tanzil Uthmani")
        )];
        if self.store.settings.show_translation {
            let names = self
                .store
                .settings
                .translations
                .iter()
                .filter(|id| !id.starts_with("qe:"))
                .map(|id| self.edition_name(id))
                .collect::<Vec<_>>();
            if !names.is_empty() {
                sources.push(format!(
                    "Translation: {} (Tanzil.net via AlQuran Cloud)",
                    names.join(", ")
                ));
            }
            sources.extend(self.translation_credits(s));
        }
        col(
            vec![card(kids, 10, 12), note(sources.join(" · "), "faint")],
            8,
        )
    }
    fn reader(&self) -> Vec<Value> {
        let [s, start] = self.reader;
        let mut blocks = vec![self.reader_hero(s)];
        let key = Request::Text(s);
        if let Some(error) =
            self.retry_banner("Couldn't load this surah", &key, &format!("retry:text:{s}"))
        {
            blocks.push(error);
            return blocks;
        }
        let Some(data) = self.data(&key) else {
            blocks.push(self.loading("Loading the surah…"));
            return blocks;
        };
        let ayahs = rows(&data["ayahs"]);
        let total = ayahs.len() as u16;
        if total == 0 {
            return blocks;
        }
        let start = start.clamp(1, total);
        let end = total.min(start + PAGE - 1);
        if total > PAGE {
            blocks.push(line(
                vec![caption(format!("Ayahs {start}–{end} of {total}"))],
                vec![
                    input(
                        &format!("jump:{}", self.jump_gen),
                        "",
                        "Go to ayah",
                        96,
                        false,
                    ),
                    tip(
                        btn("page:prev", "", "caret-left", false, false),
                        "Previous ayahs",
                    ),
                    tip(
                        btn("page:next", "", "caret-right", false, false),
                        "Next ayahs",
                    ),
                ],
                6,
            ));
        }
        if start == 1 && data["basmala"].as_bool() == Some(true) {
            blocks.extend(self.basmala(
                self.arabic_size(),
                if self.player.basmala && self.player.verse.is_some_and(|v| v[0] == s) {
                    "accent"
                } else {
                    "dim"
                },
                520,
            ));
        }
        blocks.extend(
            self.translation_credits(s)
                .into_iter()
                .map(|s| note(s, "faint")),
        );
        let (between, pad, inner) =
            [(6, 8, 4), (8, 10, 6), (14, 14, 10)][self.store.settings.spacing];
        blocks.push(col(
            (start..=end)
                .map(|a| {
                    let active =
                        self.player.verse == Some([s, a]) && !self.player.basmala && self.live();
                    let playing = active && self.playing();
                    let color = if active { "accent" } else { "faint" };
                    let sajda = rows(&data["sajda"])
                        .iter()
                        .any(|v| numeral(v) == u64::from(a));
                    let bookmark = self.store.bookmark(s, a);
                    let has_note = bookmark.is_some_and(|v| !v.note.is_empty());
                    let mut left = vec![
                        self.ayah_badge(a, active, sajda),
                        cap(format!("{s}:{a}"), color, true),
                    ];
                    if active {
                        left.push(icon("speaker-high", 14, "accent", true));
                    }
                    if bookmark.is_some() {
                        left.push(icon("bookmark-simple", 14, "yellow", true));
                    }
                    if sajda {
                        left.push(cap("Sajdah", "orange", true));
                    }
                    let mut right = vec![tip(
                        btn(
                            &format!("play:{s}:{a}"),
                            "",
                            if playing { "pause" } else { "play" },
                            false,
                            false,
                        ),
                        if playing { "Pause" } else { "Listen from here" },
                    )];
                    if bookmark.is_some() {
                        right.push(tip(
                            btn(&format!("note:{s}:{a}"), "", "note-pencil", false, false),
                            if has_note { "Edit note" } else { "Add a note" },
                        ));
                    }
                    right.push(tip(
                        btn(&format!("bm:{s}:{a}"), "", "bookmark-simple", false, false),
                        if bookmark.is_some() {
                            "Remove bookmark"
                        } else {
                            "Bookmark (B)"
                        },
                    ));
                    let mut kids = vec![
                        line(left, right, 4),
                        self.arabic(
                            ayahs[usize::from(a - 1)].as_str().unwrap_or(""),
                            self.arabic_size(),
                            if active { "accent" } else { "text" },
                            520,
                            false,
                        ),
                    ];
                    kids.extend(self.translations_for(s, a, if active { "text" } else { "dim" }));
                    if let Some(b) = bookmark.filter(|b| !b.note.is_empty()) {
                        kids.push(note(format!("Note: {}", b.note), "yellow"));
                    }
                    card(kids, inner, pad)
                })
                .collect(),
            between,
        ));
        for ed in &self.store.settings.translations {
            let key = Request::Translation(s, ed.clone());
            if let Some(error) = self.errors.get(&key) {
                blocks.push(self.banner(
                    "translate",
                    &format!("Translation unavailable: {}", self.edition_name(ed)),
                    error,
                    btn(
                        &format!("retry:tr:{ed}:{s}"),
                        "Retry",
                        "arrow-clockwise",
                        false,
                        false,
                    ),
                ));
            }
        }
        blocks.push(self.reader_footer(s, start, end, total, data));
        blocks
    }
    fn listen(&self) -> Vec<Value> {
        let Some([s, a]) = self.player.verse else {
            return vec![
                self.header(
                    "Listening",
                    "Nothing playing yet",
                    "headphones",
                    true,
                    vec![],
                ),
                self.empty(
                    "headphones",
                    "Nothing playing",
                    "Open a surah and press Play, or resume from Home.",
                ),
            ];
        };
        let st = &self.store.settings;
        let error = self.player.state == Playback::Error;
        let mut player = vec![
            line(
                vec![
                    self.progress_ring(
                        self.chapter_progress(),
                        self.state_icon(),
                        40,
                        if error { ORANGE } else { "" },
                    ),
                    words(
                        &self.where_(s, a),
                        &format!(
                            "{}% of the surah",
                            (self.chapter_progress() * 100.).round_ties_even()
                        ),
                        0,
                    ),
                ],
                vec![],
                10,
            ),
            self.player_controls(&format!("go:{s}:{a}"), "Read", "book-open"),
        ];
        if error {
            player.push(note(
                self.player.error.as_deref().unwrap_or("Playback stopped."),
                "orange",
            ));
        }
        let mut blocks = vec![
            self.header(
                &self.chapter_title(s),
                &self.narrator(&self.player.reciter),
                "headphones",
                true,
                vec![self.chapter_arabic(s, "title", "text")],
            ),
            card(player, 10, 12),
        ];
        let large = SIZES[(st.arabic_size + 1).min(SIZES.len() - 1)];
        if let Some(verse) = self.ayah(s, a) {
            if self.player.basmala {
                if let Some(b) = self.basmala(large, "accent", 520) {
                    blocks.push(card(
                        vec![
                            line(
                                vec![
                                    self.badge("sparkle", GOLD, 28, true),
                                    cap("Bismillah", "accent", true),
                                ],
                                vec![],
                                8,
                            ),
                            b,
                        ],
                        8,
                        12,
                    ));
                }
            } else {
                let mut kids = vec![
                    line(
                        vec![
                            self.ayah_badge(a, true, false),
                            cap(format!("{s}:{a}"), "accent", true),
                            icon("speaker-high", 14, "accent", true),
                        ],
                        vec![tip(
                            btn(&format!("bm:{s}:{a}"), "", "bookmark-simple", false, false),
                            if self.store.bookmark(s, a).is_some() {
                                "Remove bookmark"
                            } else {
                                "Bookmark"
                            },
                        )],
                        8,
                    ),
                    self.arabic(verse, large, "accent", 520, false),
                ];
                kids.extend(self.translations_for(s, a, "text"));
                kids.extend(
                    self.translation_credits(s)
                        .into_iter()
                        .map(|s| note(s, "faint")),
                );
                blocks.push(card(kids, 8, 14));
            }
            for n in a + u16::from(!self.player.basmala)..=a + 2 {
                if let Some(verse) = self.ayah(s, n) {
                    blocks.push(card(
                        vec![
                            line(
                                vec![
                                    self.ayah_badge(n, false, false),
                                    cap(format!("{s}:{n} · next"), "faint", false),
                                ],
                                vec![],
                                8,
                            ),
                            self.arabic(verse, self.arabic_size(), "dim", 520, false),
                        ],
                        4,
                        10,
                    ));
                }
            }
        } else if let Some(error) = self.retry_banner(
            "Couldn't load the text",
            &Request::Text(s),
            &format!("retry:text:{s}"),
        ) {
            blocks.push(error);
        } else {
            blocks.push(self.loading("Loading…"));
        }
        blocks.push(card(
            vec![
                self.dropdown(
                    "set:repeat",
                    "Repeat each ayah",
                    "How many times each one plays",
                    &REPEAT_LABELS,
                    st.repeat,
                    "repeat-once",
                    GREEN,
                ),
                self.dropdown(
                    "set:speed",
                    "Speed",
                    "How fast it is recited",
                    &SPEED_LABELS,
                    st.speed,
                    "gauge",
                    GREEN,
                ),
            ]
            .concat(),
            8,
            12,
        ));
        blocks.push(line(
            vec![btn(
                "listen:more",
                if self.listen_more {
                    "Fewer options"
                } else {
                    "More options"
                },
                if self.listen_more {
                    "caret-up"
                } else {
                    "caret-down"
                },
                false,
                false,
            )],
            vec![btn(
                "nav:reciters",
                "Change reciter",
                "microphone-stage",
                false,
                false,
            )],
            8,
        ));
        if self.listen_more {
            let [lo, hi] = self.player.range.unwrap_or([a, a]);
            blocks.extend([
                card(
                    vec![
                        self.setting_row(
                            "Volume",
                            &format!("{}%", (st.volume * 100.).round()),
                            None,
                            "speaker-high",
                            BLUE,
                        ),
                        slider(st.volume),
                    ]
                    .into_iter()
                    .chain(
                        self.dropdown(
                            "set:sleep",
                            "Sleep timer",
                            &Some(self.sleep_label())
                                .filter(|label| !label.is_empty())
                                .unwrap_or_else(|| "Stops the recitation later".into()),
                            &SLEEP_LABELS,
                            self.sleep,
                            "moon",
                            ROSE,
                        ),
                    )
                    .collect(),
                    8,
                    12,
                ),
                card(
                    vec![
                        self.setting_row(
                            "Repeat a range",
                            &format!("Loops ayahs {lo}–{hi} of this surah"),
                            Some(toggle("range:on", self.player.loop_range)),
                            "arrows-clockwise",
                            ORANGE,
                        ),
                        line(
                            vec![
                                caption("From"),
                                input("range:from", &lo.to_string(), "1", 70, false),
                                caption("to"),
                                input(
                                    "range:to",
                                    &hi.to_string(),
                                    &self.count(s).max(1).to_string(),
                                    70,
                                    false,
                                ),
                            ],
                            vec![caption("Press Enter to set")],
                            8,
                        ),
                    ],
                    8,
                    12,
                ),
                card(
                    vec![
                        self.setting_row(
                            "Play continuously",
                            "Moves on to the next ayah by itself",
                            Some(toggle("set:continuous", st.continuous)),
                            "repeat",
                            GREEN,
                        ),
                        self.setting_row(
                            "Continue to the next surah",
                            "At the end of a surah",
                            Some(toggle("set:auto_next_surah", st.auto_next_surah)),
                            "skip-forward",
                            GREEN,
                        ),
                    ],
                    8,
                    12,
                ),
            ]);
        }
        blocks
    }
    fn reciter_detail(&self, r: &Value) -> String {
        let style = str_at(r, "style");
        let lang = str_at(r, "lang");
        let bitrate = str_at(r, "bitrate");
        let mut bits = vec![if !style.is_empty() {
            style.into()
        } else if str_at(r, "kind") == "recitation" {
            "Recitation".into()
        } else {
            format!(
                "Translation · {}",
                LANGS
                    .iter()
                    .find(|(id, _)| *id == lang)
                    .map_or(lang, |(_, name)| *name)
            )
        }];
        if str_at(r, "id").starts_with("aq:") {
            bits.push("Up to 128 kbps, with a 64 kbps fallback".into());
        } else if !bitrate.is_empty() {
            bits.push(bitrate.replace("kbps", " kbps"));
        }
        bits.push(str_at(r, "provider").into());
        bits.join(" · ")
    }
    fn reciters(&self) -> Vec<Value> {
        let st = &self.store.settings;
        let mut blocks = vec![self.header(
            "Reciters",
            "Streamed verse by verse, never downloaded in full",
            "microphone-stage",
            true,
            vec![],
        )];
        if let Some(error) = self.retry_banner(
            "Couldn't load reciters",
            &Request::Reciters,
            "retry:reciters",
        ) {
            blocks.push(error);
            return blocks;
        }
        let Some(data) = self.data(&Request::Reciters) else {
            blocks.push(self.loading("Loading reciters…"));
            return blocks;
        };
        if let Some(current) = self.known_reciter(&st.reciter) {
            blocks.push(card(
                vec![line(
                    vec![
                        self.badge("microphone-stage", GREEN, 38, true),
                        words(
                            &self.narrator(&st.reciter),
                            &self.reciter_detail(current),
                            0,
                        ),
                    ],
                    vec![btn(
                        "rfav",
                        if st.fav_reciters.contains(&st.reciter) {
                            "Unfavourite"
                        } else {
                            "Favourite"
                        },
                        "star",
                        false,
                        false,
                    )],
                    8,
                )],
                8,
                12,
            ));
        }
        blocks.push(input(
            "rq",
            &self.reciter_query,
            "Search reciters",
            360,
            true,
        ));
        let q = self.reciter_query.trim().to_lowercase();
        let mut groups = [vec![], vec![], vec![]];
        for r in rows(data) {
            if !format!("{}{}", str_at(r, "name"), str_at(r, "style"))
                .to_lowercase()
                .contains(&q)
            {
                continue;
            }
            let id = str_at(r, "id");
            let on = id == st.reciter;
            let fav = st.fav_reciters.iter().any(|v| v == id);
            let mut n = item(
                format!("rec:{id}"),
                self.narrator(id),
                &self.reciter_detail(r),
                if on {
                    "check-circle"
                } else if fav {
                    "star"
                } else {
                    "microphone"
                },
            );
            if on {
                n["selected"] = true.into();
                n["trailing"] = "✓ Selected".into();
            }
            groups[if fav {
                0
            } else if str_at(r, "kind") == "recitation" {
                1
            } else {
                2
            }]
            .push(n);
        }
        if groups.iter().all(Vec::is_empty) {
            blocks.push(self.empty(
                "microphone-stage",
                "No matches",
                "No reciter matches that search.",
            ));
        }
        for ((name, glyph), items) in [
            ("Favourites", "star"),
            ("Quran recitations", "microphone-stage"),
            ("Translation audio", "translate"),
        ]
        .into_iter()
        .zip(groups)
        {
            if !items.is_empty() {
                blocks.extend([self.section(name, glyph, None), list(items)]);
            }
        }
        blocks.push(note("Audio streams from AlQuran Cloud (cdn.islamic.network), Quran.com (verses.quran.com, quranicaudio.com mirrors) and Tarteel QUL. All 114 surahs, verse by verse.","faint"));
        blocks
    }
    fn translations(&self) -> Vec<Value> {
        let st = &self.store.settings;
        let mut blocks = vec![
            self.header(
                "Translations",
                "Pick up to 4 · shown under the Arabic",
                "translate",
                true,
                vec![],
            ),
            card(
                vec![self.setting_row(
                    "Show translations",
                    "Turn off for Arabic only",
                    Some(toggle("set:show_translation", st.show_translation)),
                    "eye",
                    BLUE,
                )],
                8,
                12,
            ),
        ];
        if let Some(error) = self.retry_banner(
            "Couldn't load translations",
            &Request::Editions,
            "retry:tr-editions",
        ) {
            blocks.push(error);
            return blocks;
        }
        let Some(data) = self.data(&Request::Editions) else {
            blocks.push(self.loading("Loading translations…"));
            return blocks;
        };
        for (enc, source) in [
            (false, "Tanzil.net, served by AlQuran Cloud"),
            (true, "QuranEnc.com"),
        ] {
            let mine: Vec<_> = rows(data)
                .iter()
                .filter(|r| str_at(r, "id").starts_with("qe:") == enc)
                .collect();
            if !mine.is_empty() {
                blocks.push(cap(format!("From {source}"), "accent", true));
            }
            for (code, lang) in LANGS {
                let mut group: Vec<_> = mine
                    .iter()
                    .filter(|r| str_at(r, "lang") == code)
                    .map(|r| {
                        let id = str_at(r, "id");
                        let sub = if enc {
                            format!(
                                "QuranEnc.com · version {}",
                                r["version"]
                                    .as_str()
                                    .map_or_else(|| r["version"].to_string(), str::to_owned)
                            )
                        } else {
                            id.into()
                        };
                        line(
                            vec![col(vec![text(str_at(r, "name")), caption(sub)], 0)],
                            vec![toggle(
                                &format!("tr:{id}"),
                                st.translations.iter().any(|r| r == id),
                            )],
                            8,
                        )
                    })
                    .collect();
                if !group.is_empty() {
                    group.insert(0, self.section(lang, "translate", Some(group.len())));
                    blocks.push(card(group, 8, 12));
                }
            }
        }
        blocks.push(note("Each translation is shown exactly as published, with its translator's or publisher's name. Search does not cover the QuranEnc ones.","faint"));
        blocks
    }
    fn search_page(&self) -> Vec<Value> {
        let q = self.query.trim();
        let mut blocks = vec![
            self.header(
                "Search",
                "Surah names, 2:255, Arabic words or translation words",
                "magnifying-glass",
                true,
                vec![],
            ),
            input(
                "q",
                &self.query,
                "Type, then press Enter to search the text",
                440,
                true,
            ),
        ];
        if q.is_empty() {
            blocks.push(self.empty(
                "magnifying-glass",
                "Search the Quran",
                "Try Yaseen · 36 · 2:255 · mercy · or any Arabic word",
            ));
            return blocks;
        }
        blocks.extend(self.reference_item(q, false));
        let names: Vec<_> = self
            .find_surahs(q)
            .into_iter()
            .take(12)
            .map(|r| self.surah_item(r, "s", false))
            .collect();
        if !names.is_empty() {
            blocks.extend([self.section("Surahs", "list-bullets", None), col(names, 6)]);
        }
        if let Some(key) = &self.search {
            if let Some(err) = self.retry_banner("Search failed", key, "search:go") {
                blocks.push(err);
            } else if let Some(data) = self.data(key) {
                let id = str_at(data, "edition");
                let label = if id.starts_with("ar.") {
                    "Arabic text".into()
                } else {
                    self.edition_name(id)
                };
                let n = numeral(&data["count"]) as usize;
                let matches = rows(&data["matches"]);
                blocks.push(self.section(
                    &format!("Ayahs in {label}"),
                    "magnifying-glass",
                    Some(n),
                ));
                if matches.is_empty() {
                    blocks.push(self.empty(
                        "magnifying-glass",
                        "No ayahs found",
                        "Try fewer or different words.",
                    ));
                } else {
                    blocks.push(list(
                        matches
                            .iter()
                            .map(|m| {
                                let s = numeral(&m["s"]) as u16;
                                let a = numeral(&m["a"]);
                                let raw = str_at(m, "text");
                                let snippet = raw.char_indices().nth(110).map_or_else(
                                    || raw.to_owned(),
                                    |_| {
                                        let prefix = &raw[..raw
                                            .char_indices()
                                            .nth(107)
                                            .map_or(raw.len(), |(i, _)| i)];
                                        format!(
                                            "{}…",
                                            prefix
                                                .rsplit_once(' ')
                                                .map_or(prefix, |(first, _)| first)
                                        )
                                    },
                                );
                                item(
                                    format!("go:{s}:{a}"),
                                    format!("{} {s}:{a}", self.name(s)),
                                    &snippet,
                                    "",
                                )
                            })
                            .collect(),
                    ));
                    if matches.len() < n {
                        blocks.push(note(
                            format!(
                                "Showing the first {}. Add more words to narrow it down.",
                                matches.len()
                            ),
                            "dim",
                        ));
                    }
                }
            } else {
                blocks.push(self.loading("Searching…"));
            }
        } else if blocks.len() == 2 {
            let ed = self
                .store
                .settings
                .translations
                .iter()
                .find(|id| !id.starts_with("qe:"))
                .map_or("en.sahih", String::as_str);
            let lang = if is_arabic(q) {
                String::new()
            } else {
                format!(" in {}", self.edition_name(ed))
            };
            blocks.push(note(
                format!("Press Enter to search the Quran text{lang}."),
                "dim",
            ));
        }
        blocks
    }
    fn bookmarks(&self) -> Vec<Value> {
        let mut blocks = vec![self.header(
            "Saved",
            "Bookmarks, notes and favourites",
            "bookmarks-simple",
            true,
            vec![btn(
                "nav:history",
                "History",
                "clock-counter-clockwise",
                false,
                false,
            )],
        )];
        let mut entries: Vec<_> = self.store.library.bookmarks.iter().collect();
        entries.sort_by(|a, b| b.1.t.total_cmp(&a.1.t));
        let items: Vec<_> = entries
            .into_iter()
            .filter_map(|(key, value)| {
                let [s, a] = reference(key)?;
                let detail = if value.note.is_empty() {
                    "Bookmarked ayah".into()
                } else {
                    format!("Note: {}", value.note)
                };
                Some(item(
                    format!("go:{s}:{a}"),
                    format!("{} {s}:{a}", self.name(s)),
                    &detail,
                    if value.note.is_empty() {
                        "bookmark-simple"
                    } else {
                        "note"
                    },
                ))
            })
            .collect();
        if items.is_empty() {
            blocks.push(self.empty(
                "bookmark-simple",
                "No bookmarks yet",
                "Tap the bookmark on any ayah to keep it here, with your notes.",
            ));
        } else {
            blocks.extend([
                self.section("Bookmarks", "bookmark-simple", Some(items.len())),
                list(items),
            ]);
        }
        let fav: Vec<_> = self
            .store
            .library
            .fav_surahs
            .iter()
            .filter_map(|s| self.surah(*s))
            .map(|r| self.surah_item(r, "s", false))
            .collect();
        if !fav.is_empty() {
            blocks.extend([
                self.section("Favourite surahs", "star", Some(fav.len())),
                col(fav, 6),
            ]);
        }
        blocks
    }
    fn history(&self) -> Vec<Value> {
        let mut blocks = vec![self.header(
            "History",
            "Recent reading and listening",
            "clock-counter-clockwise",
            true,
            vec![btn("hist:clear", "Clear", "trash", false, false)],
        )];
        let lib = &self.store.library;
        for (name, glyph, entries) in [
            ("Recently played", "headphones", &lib.recent_played),
            ("Recently read", "book-open-text", &lib.recent_read),
            ("Timeline", "clock-counter-clockwise", &lib.history),
        ] {
            if entries.is_empty() {
                continue;
            }
            let timeline = name == "Timeline";
            let recents = name == "Recently played";
            blocks.push(self.section(name, glyph, (!timeline).then_some(entries.len())));
            blocks.push(list(
                entries
                    .iter()
                    .map(|r| {
                        let (s, a) = (r.s, r.a);
                        let label = format!("{} {s}:{a}", self.name(s));
                        let when = duration_label(r.t);
                        if recents {
                            item(
                                format!("playfrom:{s}:{a}"),
                                label,
                                &format!(
                                    "{} · {when}",
                                    self.narrator(r.reciter.as_deref().unwrap_or(""))
                                ),
                                "play",
                            )
                        } else if timeline {
                            let (verb, icon) = if r.kind == "play" {
                                ("Listened", "headphones")
                            } else {
                                ("Read", "book-open")
                            };
                            item(
                                format!("go:{s}:{a}"),
                                format!("{verb} · {label}"),
                                &when,
                                icon,
                            )
                        } else {
                            item(format!("go:{s}:{a}"), label, &when, "book-open")
                        }
                    })
                    .collect(),
            ));
        }
        if blocks.len() == 1 {
            blocks.push(self.empty(
                "clock-counter-clockwise",
                "Nothing yet",
                "Surahs you read or listen to show up here.",
            ));
        }
        blocks
    }
    fn note_editor(&self) -> Vec<Value> {
        let [s, a] = self.note_at;
        let mut blocks = vec![self.header(
            &format!("Note · {} {s}:{a}", self.name(s)),
            "Saved on this computer only",
            "note-pencil",
            true,
            vec![],
        )];
        if let Some(verse) = self.ayah(s, a) {
            blocks.push(card(
                vec![self.arabic(verse, self.arabic_size(), "text", 520, false)],
                8,
                12,
            ));
        }
        blocks.push(input(
            "note:text",
            &self.note,
            "Write a note and press Enter to save",
            440,
            true,
        ));
        let delete = self
            .store
            .bookmark(s, a)
            .filter(|r| !r.note.is_empty())
            .map(|_| btn("note:delete", "Delete note", "trash", false, false));
        blocks.push(line(
            vec![btn("note:save", "Save note", "check", true, false)],
            delete.into_iter().collect(),
            8,
        ));
        blocks
    }
    fn settings(&self) -> Vec<Value> {
        let st = &self.store.settings;
        let fonts = self.fonts.borrow();
        let available = fonts.installed.iter().take(4).collect::<Vec<_>>();
        let mut labels: Vec<_> = available.iter().map(|f| f.0).collect();
        labels.push("Segoe UI");
        let index = if st.arabic_font == "auto" && !available.is_empty() {
            0
        } else {
            available
                .iter()
                .position(|f| f.1 == st.arabic_font)
                .unwrap_or(available.len())
        };
        drop(fonts);
        let tr_names = if st.translations.is_empty() {
            "None".into()
        } else {
            st.translations
                .iter()
                .map(|id| self.edition_name(id))
                .collect::<Vec<_>>()
                .join(", ")
        };
        let mut reading = vec![self.section("Reading", "book-open-text", None), divider()];
        reading.extend(self.dropdown(
            "set:arabic_font",
            "Arabic font",
            "The script used for the Quran text",
            &labels,
            index,
            "text-aa",
            BLUE,
        ));
        if let Some(sample) = self.ayah(1, 1) {
            reading.push(card(
                vec![self.arabic(sample, self.arabic_size(), "text", 490, false)],
                8,
                10,
            ));
        }
        reading.extend(self.dropdown(
            "set:arabic_size",
            "Arabic text size",
            "For the ayahs you read",
            &["S", "M", "L", "XL"],
            st.arabic_size,
            "text-t",
            BLUE,
        ));
        reading.extend(self.dropdown(
            "set:spacing",
            "Spacing",
            "Room around each ayah",
            &["Compact", "Comfortable", "Airy"],
            st.spacing,
            "arrows-out-line-vertical",
            BLUE,
        ));
        reading.extend([
            divider(),
            self.setting_row(
                "Follow the recitation",
                "Moves the page to the ayah being recited",
                Some(toggle("set:follow", st.follow)),
                "arrows-down-up",
                "",
            ),
            self.setting_row(
                "Translations",
                if st.show_translation {
                    &tr_names
                } else {
                    "Hidden"
                },
                Some(btn("nav:translations", "Choose", "translate", false, false)),
                "translate",
                BLUE,
            ),
        ]);
        let mut listening = vec![
            self.section("Listening", "headphones", None),
            divider(),
            self.setting_row(
                "Reciter",
                &self.narrator(&st.reciter),
                Some(btn(
                    "nav:reciters",
                    "Change",
                    "microphone-stage",
                    false,
                    false,
                )),
                "microphone-stage",
                GREEN,
            ),
        ];
        listening.extend(self.dropdown(
            "set:speed",
            "Speed",
            "How fast it is recited",
            &SPEED_LABELS,
            st.speed,
            "gauge",
            GREEN,
        ));
        vec![
            self.header(
                "Settings",
                "Display, listening and storage",
                "gear-six",
                true,
                vec![],
            ),
            card(reading, 10, 12),
            card(
                {
                    listening.extend([
                        divider(),
                        self.setting_row(
                            "Play continuously",
                            "Next ayah starts by itself",
                            Some(toggle("set:continuous", st.continuous)),
                            "repeat",
                            GREEN,
                        ),
                        self.setting_row(
                            "Continue to the next surah",
                            "When a surah ends",
                            Some(toggle("set:auto_next_surah", st.auto_next_surah)),
                            "skip-forward",
                            GREEN,
                        ),
                        self.setting_row(
                            "Recite Bismillah first",
                            "Before every surah except At-Tawbah",
                            Some(toggle("set:basmala_audio", st.basmala_audio)),
                            "sparkle",
                            GOLD,
                        ),
                        self.setting_row(
                            "Show on the notch while playing",
                            "A ring and the ayah (2:255) in Fenn's top pill",
                            Some(toggle("set:notch", st.notch)),
                            "circle-half",
                            ROSE,
                        ),
                        self.setting_row(
                            "Show on Fenn's taskbar",
                            "What's playing, with controls on click",
                            Some(toggle("set:taskbar", st.taskbar)),
                            "squares-four",
                            ROSE,
                        ),
                    ]);
                    listening
                },
                10,
                12,
            ),
            card(
                vec![
                    self.section("Storage", "hard-drives", None),
                    divider(),
                    self.setting_row(
                        "Cache text and lists",
                        &format!(
                            "{:.1} MB of 10 MB used · audio is never stored",
                            self.api.size() as f64 / 1048576.
                        ),
                        Some(toggle("set:cache", st.cache)),
                        "database",
                        TEAL,
                    ),
                    grid(
                        2,
                        vec![
                            btn("cache:clear", "Clear cache", "broom", false, true),
                            btn("data:open", "Open data folder", "folder-open", false, true),
                        ],
                        6,
                    ),
                ],
                10,
                12,
            ),
            card(
                vec![
                    self.section("About", "heart", None),
                    divider(),
                    self.setting_row("Quran for Fenn", CREDIT, None, "book-open-text", ROSE),
                    self.setting_row("Enjoying it?", REVIEW, None, "star", GOLD),
                ],
                10,
                12,
            ),
            card(
                vec![
                    self.section("Shortcuts and sources", "info", None),
                    divider(),
                    self.setting_row(
                        "Keyboard",
                        "Space play/pause · Left/Right previous/next ayah · B bookmark · Esc back",
                        None,
                        "keyboard",
                        VIOLET,
                    ),
                    self.setting_row("Open from anywhere", "Ctrl+Alt+U", None, "command", VIOLET),
                    note(
                        "Text: Tanzil Uthmani (tanzil.net, CC BY 3.0, unchanged) via AlQuran Cloud, with Quran.com as a fallback. Translations: Tanzil.net and QuranEnc.com. Audio: Islamic Network CDN, Quran.com and Tarteel QUL, streamed for listening only.",
                        "faint",
                    ),
                ],
                10,
                12,
            ),
        ]
    }
    fn tile(&self) -> Value {
        let narrow = self.width < 240.;
        let square = narrow && self.height >= 90.;
        let large = !narrow && self.height >= 120.;
        let prev = |wide| {
            tip(
                btn("pl:prev", "", "skip-back", false, wide),
                "Previous ayah",
            )
        };
        let next = |wide| tip(btn("pl:next", "", "skip-forward", false, wide), "Next ayah");
        if self.live() {
            let [s, a] = self.player.verse.unwrap_or(self.reader);
            let reference = self.ref_label();
            let state = self.state_label();
            let color = if self.player.state == Playback::Error {
                "orange"
            } else {
                "accent"
            };
            let label = if self.player.basmala {
                String::new()
            } else {
                a.to_string()
            };
            let meter = |size| ring(self.player.progress(), size, color, &label);
            let mut name = strong(self.name(s));
            name["wrap"] = false.into();
            if square {
                name["size"] = "small".into();
                let mut main = self.player_button(false, true, false);
                if self.player.state != Playback::Error {
                    main["tooltip"] = format!(
                        "{} {reference}",
                        if self.playing() { "Pause" } else { "Play" }
                    )
                    .into();
                }
                return justify(
                    align(
                        col(
                            vec![
                                name,
                                grid(
                                    2,
                                    vec![
                                        align(
                                            col(
                                                vec![tip(
                                                    meter(28),
                                                    &format!("{reference} · {state}"),
                                                )],
                                                8,
                                            ),
                                            "center",
                                        ),
                                        main,
                                        prev(true),
                                        next(true),
                                    ],
                                    4,
                                ),
                            ],
                            6,
                        ),
                        "center",
                    ),
                    "center",
                );
            }
            let info = row(
                vec![
                    meter(if large { 38 } else { 34 }),
                    col(vec![name, caption(format!("{reference} · {state}"))], 0),
                    spacer(),
                ],
                8,
            );
            if narrow {
                return info;
            }
            let controls = row(
                vec![
                    spacer(),
                    prev(false),
                    self.player_button(false, false, false),
                    next(false),
                    spacer(),
                ],
                if large { 10 } else { 4 },
            );
            return if large {
                justify(col(vec![info, controls], 12), "center")
            } else {
                row(vec![info, controls], 8)
            };
        }
        let last = self.store.library.last_read;
        let session = self.store.library.session.as_ref();
        let read = || last.map(|[s, a]| (self.name(s), a));
        let mut name = strong(read().map_or_else(|| "Quran".into(), |(n, _)| n));
        name["wrap"] = false.into();
        if square {
            let (n, detail) = read()
                .or_else(|| session.map(|r| (self.name(r.s), r.a)))
                .map_or(("Quran".into(), "Read and listen".into()), |(name, a)| {
                    (name, format!("Ayah {a}"))
                });
            name["text"] = n.into();
            name["size"] = "small".into();
            let mut buttons = vec![];
            if last.is_some() || session.is_none() {
                buttons.push(tip(
                    btn("tile:read", "", "book-open", session.is_none(), true),
                    if last.is_some() {
                        "Continue reading"
                    } else {
                        "Open Quran"
                    },
                ));
            }
            if let Some(r) = session {
                buttons.push(tip(
                    btn("resume", "", "play", true, true),
                    &format!("Resume listening · {} {}:{}", self.name(r.s), r.s, r.a),
                ));
            }
            return justify(
                col(
                    vec![
                        row(
                            vec![
                                icon("book-open-text", 14, "accent", true),
                                cap("Quran", "accent", true),
                                spacer(),
                            ],
                            4,
                        ),
                        col(vec![name, caption(detail)], 0),
                        grid(buttons.len(), buttons, 4),
                    ],
                    6,
                ),
                "center",
            );
        }
        let detail = last.map_or_else(
            || "Read and listen".into(),
            |[s, a]| format!("Continue at {s}:{a}"),
        );
        let info = row(
            vec![
                icon("book-open-text", 28, "accent", true),
                col(vec![name, caption(detail)], 0),
                spacer(),
            ],
            8,
        );
        if large && (last.is_some() || session.is_some()) {
            let button = if session.is_some() {
                btn("resume", "Resume", "play", true, false)
            } else {
                btn("tile:read", "Read", "book-open", true, false)
            };
            return justify(
                col(
                    vec![
                        info,
                        node!("row","children":[spacer(),button,spacer()],"align":"center"),
                    ],
                    12,
                ),
                "center",
            );
        }
        info
    }
    fn preview_view(&self) -> Value {
        let content = if self.live() {
            let [s, a] = self.player.verse.unwrap_or(self.reader);
            let time = if self.player.length > 0 {
                format!(
                    "{} / {}",
                    mmss(self.player.position),
                    mmss(self.player.length)
                )
            } else {
                format!(
                    "{}% of the surah",
                    (self.chapter_progress() * 100.).round_ties_even()
                )
            };
            self.hero(
                256.,
                (self.state_icon(), ""),
                &format!("{} · {time}", self.state_label()),
                &self.name(s),
                &self.where_(s, a),
                Some(self.player.progress()),
            )
        } else {
            let lib = &self.store.library;
            let detail = if let Some([s, a]) = lib.last_read {
                format!("Continue at {} {s}:{a}", self.name(s))
            } else if let Some(r) = &lib.session {
                format!("Resume {} {}:{}", self.name(r.s), r.s, r.a)
            } else {
                "Read and listen to the Quran".into()
            };
            col(
                vec![
                    self.hero(
                        256.,
                        ("book-open-text", ""),
                        "Read and listen",
                        "Quran",
                        &detail,
                        None,
                    ),
                    caption("Click for options · Right-click for the menu"),
                ],
                8,
            )
        };
        // Only the idle card's caption gets cut off without the extra room.
        let mut children = vec![content];
        if !self.live() {
            children.push(space(40));
        }
        node!("column","children":children)
    }
    fn popup_view(&self) -> Value {
        if self.live() {
            let [s, a] = self.player.verse.unwrap_or(self.reader);
            let error = self.player.state == Playback::Error;
            let mut items = vec![self.hero(
                332.,
                (self.state_icon(), self.arabic_of(s)),
                self.state_label(),
                &self.chapter_title(s),
                &self.where_(s, a),
                Some(self.chapter_progress()),
            )];
            let body = if self.player.basmala {
                self.basmala("title", "accent", 294)
            } else {
                self.ayah(s, a)
                    .map(|v| self.arabic(v, "title", "accent", 294, false))
            };
            if let Some(body) = body {
                items.push(card(vec![body], 8, 10));
            }
            if error {
                items.push(note(
                    self.player.error.as_deref().unwrap_or("Playback stopped."),
                    "orange",
                ));
            }
            items.push(self.player_controls("bar:open", "Open", "arrow-square-out"));
            return node!("column","children":[col(items,10)]);
        }
        let lib = &self.store.library;
        let mut items = vec![self.hero(
            332.,
            ("book-open-text", ""),
            "Assalamu alaikum",
            "The Holy Quran",
            "Read, listen and keep your place",
            None,
        )];
        let empty = lib.last_read.is_none() && lib.session.is_none();
        if let Some([s, a]) = lib.last_read {
            items.extend([
                line(
                    vec![
                        icon("book-open-text", 20, "accent", true),
                        words(
                            "Continue reading",
                            &format!("{} · Ayah {a}", self.name(s)),
                            0,
                        ),
                    ],
                    vec![btn("bar:read", "Read", "book-open", true, false)],
                    10,
                ),
                divider(),
            ]);
        }
        if let Some(r) = &lib.session {
            let mut detail = format!("{} · Ayah {}", self.name(r.s), r.a);
            if let Some(reciter) = self.known_reciter(&r.reciter) {
                detail.push_str(&format!(" · {}", str_at(reciter, "name")));
            }
            items.extend([
                line(
                    vec![
                        icon("headphones", 20, "accent", true),
                        words("Resume listening", &detail, 0),
                    ],
                    vec![btn(
                        "resume",
                        "Play",
                        "play",
                        lib.last_read.is_none(),
                        false,
                    )],
                    10,
                ),
                divider(),
            ]);
        }
        if empty {
            items.push(caption("Pick a surah to read or listen to."));
        }
        items.extend([
            line(
                vec![caption("Surahs, search, bookmarks and settings")],
                vec![btn(
                    "bar:open",
                    "Open Quran",
                    "arrow-square-out",
                    false,
                    false,
                )],
                8,
            ),
            space(6),
        ]);
        node!("column","children":[col(items,10)])
    }
    fn bar(&self) -> Value {
        if !self.store.settings.taskbar {
            return node!("bar","segments":[]);
        }
        let mut menu = vec![];
        let (segment, tooltip) = if self.live() {
            let s = self.player.verse.unwrap_or(self.reader)[0];
            let name = self.name(s);
            let reference = self.ref_label();
            let state = self.state_label();
            let mut tooltip = format!("{name} {reference} · {state}");
            if let Some(r) = self.known_reciter(&self.player.reciter) {
                tooltip.push_str(&format!(" · {}", str_at(r, "name")));
            }
            tooltip.push_str(" · Click for controls");
            let mut seg = json!({"text":reference,"icon":"book-open-text","sub":if state=="Playing"{name}else{format!("{state} · {name}")},
                "color":if self.player.state==Playback::Error{"orange"}else{"accent"},"ring":self.chapter_progress()});
            if self.player.state == Playback::Paused {
                seg["dim"] = true.into();
            }
            menu.extend([json!({"id":"pl:toggle","label":if self.playing(){"Pause"}else{"Play"},"icon":if self.playing(){"pause"}else{"play"}}),
                json!({"id":"pl:next","label":"Next ayah","icon":"skip-forward"}),
                json!({"id":"pl:prev","label":"Previous ayah","icon":"skip-back"}),
                json!({"id":"pl:stop","label":"Stop","icon":"stop"})]);
            (seg, tooltip)
        } else {
            if self.store.library.session.is_some() {
                menu.push(json!({"id":"resume","label":"Resume listening","icon":"play"}));
            }
            (
                json!({"text":"","icon":"book-open-text","color":"accent"}),
                self.store.library.last_read.map_or_else(
                    || "Quran · Read and listen · Click to open".into(),
                    |[s, a]| {
                        format!(
                            "Quran · Continue at {} {s}:{a} · Click to open",
                            self.name(s)
                        )
                    },
                ),
            )
        };
        menu.extend([
            json!({"id":"bar:open","label":"Open Quran","icon":"book-open-text"}),
            json!({"id":"bar:hide","label":"Hide from taskbar","icon":"x-circle"}),
        ]);
        node!("bar","segments":[segment],"tooltip":tooltip,"menu":menu)
    }
    pub fn views(&self) -> Vec<(&'static str, Value)> {
        let mut output = vec![("tile", node!("tile","view":self.tile()))];
        let badge = if self.store.settings.notch && self.live() {
            json!({"kind":"ring","progress":self.chapter_progress(),"label":self.ref_label()})
        } else {
            Value::Null
        };
        output.extend([("badge",node!("badge","badge":badge)),
            ("active",node!("active","active":self.store.settings.notch&&self.player.state==Playback::Playing))]);
        if self.taskbar {
            output.push(("bar", self.bar()));
            if self.store.settings.taskbar {
                if self.preview || !self.sent.contains_key("preview") {
                    output.push(("preview", node!("preview","view":self.preview_view())));
                }
                if self.popup || !self.sent.contains_key("popup") {
                    output.push((
                        "popup",
                        node!("popup","title":"Quran","view":self.popup_view()),
                    ));
                }
            }
        }
        if self.page_open || !self.sent.contains_key("page") {
            let view = if self.page_open {
                let blocks = match self.screen {
                    Screen::Home => self.home(),
                    Screen::Read => self.reader(),
                    Screen::Listen => self.listen(),
                    Screen::Search => self.search_page(),
                    Screen::Bookmarks => self.bookmarks(),
                    Screen::Reciters => self.reciters(),
                    Screen::Translations => self.translations(),
                    Screen::History => self.history(),
                    Screen::Settings => self.settings(),
                    Screen::Note => self.note_editor(),
                };
                let reader_loaded = self.screen == Screen::Read
                    && self.data(&Request::Text(self.reader[0])).is_some();
                let listening = self.screen == Screen::Listen && self.player.verse.is_some();
                let id = match (self.screen, reader_loaded) {
                    (Screen::Read, true) => format!("read:{}:{}", self.reader[0], self.reader[1]),
                    (Screen::Read, false) => format!("read:{}", self.reader[0]),
                    (Screen::Home, _)
                        if !self.home_query.trim().is_empty()
                            && self.data(&Request::Surahs).is_some() =>
                    {
                        "home:q".into()
                    }
                    _ => self.screen.key().into(),
                };
                let mut root = vec![];
                if reader_loaded || listening {
                    root.push(
                        node!("canvas","height":1,"width":1,"id":"keys","keys":true,"shapes":[]),
                    );
                }
                if !listening {
                    root.extend(self.mini_player());
                }
                let body = justify(col(blocks, 12), "start");
                root.push(node!("column","children":[node!("row","children":[body,space(10)])],"scroll":true,"justify":"start","id":id));
                justify(col(root, 8), "start")
            } else {
                text(" ")
            };
            output.push(("page",node!("page","view":view,"actions":[
                {"id":"nav:settings","icon":"gear-six","tooltip":"Settings"},
                {"id":"nav:bookmarks","icon":"bookmarks-simple","tooltip":"Saved: bookmarks, notes, history"},
                {"id":"nav:home","icon":"house","tooltip":"Home: all surahs"}])));
        }
        output
    }
}
fn parse_color(value: &str) -> Option<[u8; 3]> {
    let hex = value.strip_prefix('#')?;
    if hex.len() != 6 || !hex.bytes().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    Some([
        u8::from_str_radix(&hex[..2], 16).ok()?,
        u8::from_str_radix(&hex[2..4], 16).ok()?,
        u8::from_str_radix(&hex[4..], 16).ok()?,
    ])
}
fn section_color(glyph: &str) -> &'static str {
    match glyph {
        "star" | "bookmark-simple" => GOLD,
        "lightning" => GOLD,
        "list-bullets" | "translate" | "magnifying-glass" => BLUE,
        "headphones" | "microphone-stage" => GREEN,
        "clock-counter-clockwise" | "info" => VIOLET,
        "hard-drives" => TEAL,
        "heart" => ROSE,
        _ => "",
    }
}
/// Canvas words neither wrap nor shrink.
fn clip(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.into();
    }
    s.chars().take(max - 1).chain(['…']).collect()
}
fn rect(x: f64, y: f64, w: f64, h: f64, radius: f64, fill: &str) -> Value {
    node!("rect","x":x,"y":y,"w":w,"h":h,"radius":radius,"fill":fill)
}
fn circle(x: f64, y: f64, r: f64, fill: &str) -> Value {
    node!("circle","x":x,"y":y,"r":r,"fill":fill)
}
/// `y` is the middle of the text.
fn words_on(x: f64, y: f64, text: &str, size: u8, color: &str, bold: bool) -> Value {
    node!("text","x":x,"y":y,"text":text,"size":size,"color":color,"anchor":"start","bold":bold)
}
/// The eight-pointed star of Islamic ornament: two squares, one turned by 45 degrees.
fn star(x: f64, y: f64, r: f64, fill: &str) -> [Value; 2] {
    let d = (r * std::f64::consts::FRAC_1_SQRT_2 * 10.).round() / 10.;
    [
        node!("polygon","points":[[x, y - r], [x + r, y], [x, y + r], [x - r, y]],"fill":fill),
        node!("polygon","points":[[x - d, y - d], [x + d, y - d], [x + d, y + d], [x - d, y + d]],"fill":fill),
    ]
}
