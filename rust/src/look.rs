//! 창과 위젯이 같이 쓰는 것: 색, 상태 그림, 화면에 쓸 값.

use crate::game::{Mode, State};
use crate::lang::{Lang, fill, tr};
use crate::settings::key_name;
use crate::trf;

pub const BACKGROUND: u32 = 0x171719;
pub const SURFACE: u32 = 0x202024;
pub const RAISED: u32 = 0x29292e;
pub const HOVER: u32 = 0x303036;
pub const LINE: u32 = 0x34343a;
pub const TEXT: u32 = 0xeeeef1;
pub const MUTED: u32 = 0xa5a5b0;
pub const ACCENT: u32 = 0xb4b0ef;
pub const ACCENT_HOVER: u32 = 0xc6c2fb;
pub const ON_ACCENT: u32 = 0x202027;
pub const DANGER: u32 = 0xf197a0;
pub const DANGER_HOVER: u32 = 0x422a30;
pub const SUCCESS: u32 = 0xa5ccb4;

/// 크기가 12(상태)나 64(아이콘)인 칸에 그리는 조각.
pub enum Shape {
    /// 볼록한 다각형
    Poly(u32, Vec<[f32; 2]>),
    /// 둥근 사각형 (왼쪽, 위, 오른쪽, 아래), 모서리 반지름
    Round(u32, [f32; 4], f32),
    /// 이은 선과 굵기
    Line(u32, Vec<[f32; 2]>, f32),
}

impl Mode {
    pub fn color(self) -> u32 {
        match self {
            Mode::Running | Mode::Dry => ACCENT,
            Mode::Waiting | Mode::Stopped => MUTED,
            Mode::Reached => SUCCESS,
            Mode::Failed => DANGER,
        }
    }

    /// 상태 그림 (12칸).
    pub fn shapes(self) -> Vec<Shape> {
        let c = self.color();
        match self {
            Mode::Running => vec![Shape::Poly(c, vec![[2.5, 1.0], [11.0, 6.0], [2.5, 11.0]])],
            Mode::Dry => vec![Shape::Round(c, [1.0, 1.0, 11.0, 11.0], 5.0)],
            Mode::Waiting => vec![Shape::Round(c, [2.0, 1.5, 5.0, 10.5], 0.8), Shape::Round(c, [7.0, 1.5, 10.0, 10.5], 0.8)],
            Mode::Stopped => vec![Shape::Round(c, [2.0, 2.0, 10.0, 10.0], 1.0)],
            Mode::Reached => vec![
                Shape::Round(c, [0.0, 0.0, 12.0, 12.0], 2.0),
                Shape::Line(SURFACE, vec![[3.0, 6.2], [5.2, 8.4], [9.2, 3.8]], 1.8),
            ],
            Mode::Failed => vec![
                Shape::Poly(c, vec![[6.0, 0.5], [11.8, 11.0], [0.2, 11.0]]),
                Shape::Round(SURFACE, [5.3, 4.0, 6.7, 7.6], 0.0),
                Shape::Round(SURFACE, [5.3, 8.6, 6.7, 10.0], 0.0),
            ],
        }
    }
}

/// 트레이와 작업표시줄 아이콘 (64칸): 상태 색 위의 커피잔.
pub fn coffee(color: u32) -> Vec<Shape> {
    vec![
        Shape::Round(color, [2.0, 2.0, 62.0, 62.0], 16.0),
        Shape::Round(ON_ACCENT, [35.5, 21.5, 53.5, 40.5], 9.0),
        Shape::Round(color, [40.5, 26.5, 48.5, 35.5], 4.0),
        Shape::Round(ON_ACCENT, [15.0, 19.0, 44.0, 45.0], 7.0),
        Shape::Round(ON_ACCENT, [13.0, 48.0, 47.0, 52.0], 2.0),
    ]
}

impl Shape {
    fn color(&self) -> u32 {
        match self {
            Shape::Poly(c, _) | Shape::Round(c, ..) | Shape::Line(c, ..) => *c,
        }
    }

    fn contains(&self, x: f32, y: f32) -> bool {
        match self {
            Shape::Poly(_, points) => {
                let sides = points.iter().zip(points.iter().cycle().skip(1));
                let turns: Vec<f32> = sides.map(|(a, b)| (b[0] - a[0]) * (y - a[1]) - (b[1] - a[1]) * (x - a[0])).collect();
                turns.iter().all(|t| *t >= 0.0) || turns.iter().all(|t| *t <= 0.0)
            }
            Shape::Round(_, r, radius) => in_round(x, y, *r, *radius),
            Shape::Line(_, points, width) => points.windows(2).any(|s| {
                let (a, d) = (s[0], [s[1][0] - s[0][0], s[1][1] - s[0][1]]);
                let t = (((x - a[0]) * d[0] + (y - a[1]) * d[1]) / (d[0] * d[0] + d[1] * d[1])).clamp(0.0, 1.0);
                (x - a[0] - d[0] * t).hypot(y - a[1] - d[1] * t) <= width / 2.0
            }),
        }
    }
}

pub fn in_round(x: f32, y: f32, [l, t, r, b]: [f32; 4], radius: f32) -> bool {
    let dx = (l + radius - x).max(x - r + radius).max(0.0);
    let dy = (t + radius - y).max(y - b + radius).max(0.0);
    (l..r).contains(&x) && (t..b).contains(&y) && dx * dx + dy * dy <= radius * radius
}

/// 픽셀 안에서 조건에 맞는 비율 (0~1).
pub fn coverage(x: usize, y: usize, inside: impl Fn(f32, f32) -> bool) -> f32 {
    let part = |i: usize| (i as f32 + 0.5) / 4.0;
    (0..16).filter(|i| inside(x as f32 + part(i % 4), y as f32 + part(i / 4))).count() as f32 / 16.0
}

/// 조각을 (B, G, R, A) 픽셀에 그린다. 알파가 곱해진 형식이다. 한 칸이 scale 픽셀이다.
pub fn draw(pixels: &mut [u8], width: usize, shapes: &[Shape], at: (f32, f32), cells: f32, scale: f32) {
    let height = pixels.len() / 4 / width;
    let range = |start: f32, limit: usize| (start.max(0.0) as usize)..(((start + cells * scale).ceil() as usize + 1).min(limit));
    for shape in shapes {
        let [_, r, g, b] = shape.color().to_be_bytes();
        for y in range(at.1, height) {
            for x in range(at.0, width) {
                let k = coverage(x, y, |px, py| shape.contains((px - at.0) / scale, (py - at.1) / scale));
                if k > 0.0 {
                    let i = (y * width + x) * 4;
                    for (old, new) in pixels[i..i + 4].iter_mut().zip([b, g, r, 255]) {
                        *old = (f32::from(new) * k + f32::from(*old) * (1.0 - k)).round() as u8;
                    }
                }
            }
        }
    }
}

/// 커피잔 아이콘 (R, G, B, A), 알파를 곱하지 않은 형식.
pub fn coffee_rgba(color: u32, size: usize) -> Vec<u8> {
    let mut px = vec![0; size * size * 4];
    draw(&mut px, size, &coffee(color), (0.0, 0.0), 64.0, size as f32 / 64.0);
    for p in px.chunks_exact_mut(4) {
        let a = u32::from(p[3]).max(1);
        let [b, g, r] = [p[0], p[1], p[2]].map(|c| (u32::from(c) * 255 / a).min(255) as u8);
        (p[0], p[1], p[2]) = (r, g, b);
    }
    px
}

/// 매크로 상태를 화면에 쓸 값으로. 창과 위젯이 같은 값을 보여 준다.
#[derive(Clone, Debug, PartialEq)]
pub struct View {
    pub lang: Lang,
    pub mode: Mode,
    pub title: String,
    pub clock: String,
    pub key: String,
    pub detail: String,
    pub done: u32,
    pub retries: u32,
    pub score: Option<u32>,
    pub target: Option<u32>,
    pub running: bool,
    pub ratio: Option<f32>,
}

impl View {
    pub fn of(s: &State) -> View {
        let lang = s.data().lang;
        let (mode, key) = (s.mode(), key_name(s.data().key_toggle));
        let state = tr(lang, mode.korean());
        let (text, values) = &s.message;
        let detail = if mode == Mode::Waiting {
            tr(lang, "게임 화면을 클릭하면 이어서 진행합니다").into()
        } else if let Some(order) = &s.order {
            order.iter().map(|i| tr(lang, i.korean())).collect::<Vec<_>>().join(" + ")
        } else if text.is_empty() {
            trf!(lang, "{key}를 누르면 시작합니다", key = key)
        } else {
            fill(tr(lang, text), values)
        };
        View {
            lang,
            mode,
            title: if s.round > 1 { trf!(lang, "{state} · {n}판째", state = state, n = s.round) } else { state.into() },
            clock: clock_text(s.clock()),
            key,
            detail,
            done: s.done,
            retries: s.retries,
            score: s.gate.value,
            target: s.goal(),
            running: s.running,
            ratio: s.progress(),
        }
    }

    /// 문서 그림에 쓰는 예시 값.
    #[cfg(any(debug_assertions, test))]
    pub fn example(lang: Lang) -> View {
        use crate::vision::Item::*;
        View {
            lang,
            mode: Mode::Running,
            title: tr(lang, Mode::Running.korean()).into(),
            clock: "01:45".into(),
            key: "F8".into(),
            detail: [Blue, Medium, Hazelnut, Snowtop].map(|i| tr(lang, i.korean())).join(" + "),
            done: 48,
            retries: 0,
            score: Some(12400),
            target: Some(25000),
            running: true,
            ratio: Some(0.496),
        }
    }

    /// 시작/정지 버튼 글자. 영어에서는 상태 "정지"(Stopped)와 구분한다.
    pub fn action(&self) -> &'static str {
        match (self.running, self.lang) {
            (true, Lang::En) => "Stop",
            (true, Lang::Ko) => "정지",
            (false, lang) => tr(lang, "시작"),
        }
    }
}

pub fn clock_text(seconds: f64) -> String {
    let (m, s) = (seconds as u64 / 60, seconds as u64 % 60);
    if m >= 60 { format!("{}:{:02}:{s:02}", m / 60, m % 60) } else { format!("{m:02}:{s:02}") }
}

/// 1234567 -> 1,234,567
pub fn comma(n: u32) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}
