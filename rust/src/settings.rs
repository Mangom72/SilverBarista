//! 설정. 바꾸는 즉시 settings.json 에 저장한다. 파일 형식은 파이썬 버전(1.x)과 같다.

use std::path::PathBuf;

use serde_json::{Map, Value, json};

use crate::lang::{Lang, tr};
use crate::trf;

pub const GFN: &str = "geforcenow.exe";
// 보상: 500점당 상자 1개, 한 판에 최대 50개. 상자당 일정표 2장, 보상 2,000.
pub const BOX_POINTS: u32 = 500;
pub const BOX_MAX: u32 = 50;
pub const BOX_TICKETS: u32 = 2;
pub const BOX_REWARD: u32 = 2000;
pub const TICKETS_LIMIT: u32 = 1000; // 설정할 수 있는 목표 일정표 수

/// 한 판의 점수로 받을 상자 수.
pub fn boxes_of(score: Option<u32>) -> u32 {
    (score.unwrap_or(0) / BOX_POINTS).min(BOX_MAX)
}

/// 일정표 한 단위를 더하거나 뺀다. 홀수에서는 누른 방향의 가장 가까운 짝수로 먼저 간다.
pub fn step_tickets(now: u32, up: bool) -> u32 {
    let next = if up { (now / BOX_TICKETS + 1) * BOX_TICKETS } else { now.div_ceil(BOX_TICKETS).saturating_sub(1) * BOX_TICKETS };
    next.clamp(BOX_TICKETS, TICKETS_LIMIT)
}

/// 단축키 F1~F12. 0은 없음.
pub fn key_name(key: u8) -> String {
    if key == 0 { String::new() } else { format!("F{key}") }
}

fn key_number(value: &Value) -> Option<u8> {
    let text = value.as_str()?;
    (0..=12).find(|k| key_name(*k) == text)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Data {
    pub lang: Lang,
    /// 게임 창의 실행 파일 이름 (제목은 바뀔 수 있다)
    pub window: String,
    pub target_on: bool,
    pub tickets: u32,
    pub auto_exit: bool,
    /// "제조 시작" 화면에서 켜면 남은 일정표를 모두 쓸지
    pub use_all: bool,
    pub auto_update: bool,
    pub widget: bool,
    /// 위젯을 점수 왼쪽에 둘지, 화면 왼쪽 위에 둘지
    pub widget_right: bool,
    pub key_toggle: u8,
    pub key_quit: u8,
    pub dry: bool,
}

impl Default for Data {
    fn default() -> Self {
        Data {
            lang: Lang::system(),
            window: GFN.into(),
            target_on: true,
            tickets: 100,
            auto_exit: true,
            use_all: false,
            auto_update: true,
            widget: true,
            widget_right: true,
            key_toggle: 8,
            key_quit: 9,
            dry: false,
        }
    }
}

fn window_ok(name: &str) -> bool {
    (5..260).contains(&name.chars().count()) && name.ends_with(".exe") && name == name.to_lowercase()
}

fn tickets_ok(n: u64) -> bool {
    (u64::from(BOX_TICKETS)..=u64::from(TICKETS_LIMIT)).contains(&n)
}

impl Data {
    /// 목표 일정표로 받을 수 있는 상자 수. 한 장이 남으면 버린다.
    pub fn boxes(&self) -> u32 {
        self.tickets / BOX_TICKETS
    }

    /// 쓸 수 있는 값만 받아들인다.
    fn read(saved: &Map<String, Value>) -> Data {
        let mut d = Data::default();
        let get = |key: &str| saved.get(key);
        if let Some(lang) = get("lang").and_then(|x| Lang::ALL.into_iter().find(|l| x.as_str() == Some(l.code()))) {
            d.lang = lang;
        }
        if let Some(window) = window_of(saved) {
            d.window = window;
        }
        if let Some(n) = get("tickets").and_then(Value::as_u64).filter(|n| tickets_ok(*n)) {
            d.tickets = n as u32;
        }
        match get("widget_pos").and_then(Value::as_str) {
            Some("right") => d.widget_right = true,
            Some("left") => d.widget_right = false,
            _ => {}
        }
        for (key, slot) in [("target_on", &mut d.target_on), ("auto_exit", &mut d.auto_exit), ("use_all", &mut d.use_all), ("auto_update", &mut d.auto_update), ("widget", &mut d.widget), ("dry", &mut d.dry)] {
            if let Some(on) = get(key).and_then(Value::as_bool) {
                *slot = on;
            }
        }
        if let Some(key) = get("key_toggle").and_then(key_number).filter(|k| *k > 0) {
            d.key_toggle = key;
        }
        if let Some(key) = get("key_quit").and_then(key_number) {
            d.key_quit = key;
        }
        if d.key_toggle == d.key_quit {
            (d.key_toggle, d.key_quit) = (8, 9);
        }
        d
    }

    fn write(&self, chosen: bool) -> Value {
        let mut out = Map::new();
        out.insert("lang".into(), json!(self.lang.code()));
        if chosen {
            out.insert("window".into(), json!(self.window));
        }
        out.insert("target_on".into(), json!(self.target_on));
        out.insert("tickets".into(), json!(self.tickets));
        out.insert("auto_exit".into(), json!(self.auto_exit));
        out.insert("use_all".into(), json!(self.use_all));
        out.insert("auto_update".into(), json!(self.auto_update));
        out.insert("widget".into(), json!(self.widget));
        out.insert("widget_pos".into(), json!(if self.widget_right { "right" } else { "left" }));
        out.insert("key_toggle".into(), json!(key_name(self.key_toggle)));
        out.insert("key_quit".into(), json!(key_name(self.key_quit)));
        out.insert("dry".into(), json!(self.dry));
        Value::Object(out)
    }
}

fn window_of(saved: &Map<String, Value>) -> Option<String> {
    saved.get("window").and_then(Value::as_str).filter(|w| window_ok(w)).map(String::from)
}

pub struct Settings {
    path: PathBuf,
    pub data: Data,
    /// 창을 고른 적이 없으면 앱이 SilverPalace를 찾아 고른다.
    pub chosen: bool,
}

impl Settings {
    pub fn load(path: PathBuf) -> Self {
        let saved = std::fs::read_to_string(&path).ok().and_then(|text| serde_json::from_str::<Value>(&text).ok());
        let saved = saved.as_ref().and_then(Value::as_object).cloned().unwrap_or_default();
        Settings { path, data: Data::read(&saved), chosen: window_of(&saved).is_some() }
    }

    /// 바꿔서 저장한다. 실패하면 아무것도 바꾸지 않고 사용자에게 보여 줄 이유를 돌려준다.
    pub fn set(&mut self, new: Data) -> Result<(), String> {
        let lang = self.data.lang;
        if !window_ok(&new.window) || !tickets_ok(new.tickets.into()) || !(1..=12).contains(&new.key_toggle) || new.key_quit > 12 {
            return Err(tr(lang, "쓸 수 없는 값입니다.").into());
        }
        if new.key_toggle == new.key_quit {
            return Err(trf!(lang, "{key}는 이미 다른 동작에 쓰고 있습니다.", key = key_name(new.key_quit)));
        }
        self.store(new, self.chosen)
    }

    /// 게임 창을 고른다.
    pub fn pick(&mut self, window: &str) -> Result<(), String> {
        if !window_ok(window) {
            return Err(tr(self.data.lang, "쓸 수 없는 값입니다.").into());
        }
        self.store(Data { window: window.into(), ..self.data.clone() }, true)
    }

    fn store(&mut self, new: Data, chosen: bool) -> Result<(), String> {
        let text = serde_json::to_string_pretty(&new.write(chosen)).unwrap_or_default();
        let temp = self.path.with_extension("tmp");
        let saved = self.path.parent().map_or(Ok(()), std::fs::create_dir_all);
        saved.and_then(|()| std::fs::write(&temp, text)).and_then(|()| std::fs::rename(&temp, &self.path))
            .map_err(|_| tr(self.data.lang, "설정을 저장하지 못했습니다.").to_string())?;
        (self.data, self.chosen) = (new, chosen);
        Ok(())
    }
}
