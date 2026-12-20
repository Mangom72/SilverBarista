//! 화면 인식. 모든 좌표는 2000x1125 기준이고, 캡처 쪽에서 이 크기로 맞춰 넘긴다.

use std::sync::LazyLock;

use crate::image::{Img, Scene, Template, resize, resize_by};

pub const BASE_W: f64 = 2000.0;
pub const BASE_H: f64 = 1125.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Item {
    Orange,
    Blue,
    Green,
    Small,
    Medium,
    Large,
    Milk,
    Ice,
    Water,
    Vanilla,
    Hazelnut,
    Caramel,
    Snowtop,
}

impl Item {
    pub const ALL: [Item; 13] = [
        Item::Orange, Item::Blue, Item::Green, Item::Small, Item::Medium, Item::Large, Item::Milk, Item::Ice, Item::Water,
        Item::Vanilla, Item::Hazelnut, Item::Caramel, Item::Snowtop,
    ];

    pub fn bean(self) -> bool {
        self <= Item::Green
    }

    pub fn cup(self) -> bool {
        matches!(self, Item::Small | Item::Medium | Item::Large)
    }

    pub fn topping(self) -> bool {
        self >= Item::Milk
    }

    fn syrup(self) -> bool {
        matches!(self, Item::Vanilla | Item::Hazelnut | Item::Caramel)
    }

    pub fn korean(self) -> &'static str {
        ["과일향", "와인향", "우디향", "스몰", "미디엄", "라지", "우유", "얼음", "뜨거운 물", "바닐라", "헤이즐넛", "캐러멜", "스노우탑"]
            [self as usize]
    }
}

pub type Order = Vec<Item>;

/// 영역 (x, y, w, h)
pub type Region = (usize, usize, usize, usize);
pub const CARDS: Region = (150, 206, 435, 512); // 주문 카드 세 장의 재료 칸
pub const HEADER: Region = (1490, 144, 190, 52); // 패널 첫 제목 (단계 판별)
pub const DIALOG: Region = (910, 404, 180, 56); // 초기화 확인창 제목
pub const BAR: Region = (1255, 270, 110, 575); // 스노우탑 타이밍 바
pub const SCORE: Region = (1778, 42, 174, 42); // 우상단 점수
pub const PAUSE: Region = (130, 996, 144, 60); // 일시 정지 메뉴의 "영업 종료"
pub const RESULT: Region = (926, 484, 148, 58); // 결과 화면의 "경영 점수"
pub const REWARD: Region = (932, 1000, 136, 58); // 보상 화면의 "다시 도전"
pub const CLAIMED: Region = (1196, 1000, 136, 58); // 수령한 뒤 화면의 "다시 도전"
pub const COST: Region = (1370, 960, 110, 32); // "보상 수령" 위의 일정표 소모량
pub const COUNT: Region = (930, 608, 140, 36); // 보상 화면의 상자 개수 "고른 수/번 수"
pub const PEAK: Region = (1366, 214, 194, 80); // 영업을 시작하기 전 화면의 제목 "영업 피크"
pub const START: Region = (1650, 950, 126, 56); // 그 화면의 "제조 시작"
pub const TICKETS: Region = (1660, 42, 133, 36); // 그 화면의 남은 일정표 "50/300"
pub const NEXT: Region = (1728, 1014, 50, 30); // "다음" 글자 (활성 여부)

pub const SLOT_X: [usize; 4] = [210, 315, 420, 525];
pub const SLOT_Y: [usize; 3] = [290, 467, 644];
const HALF_W: usize = 54;
const HALF_H: usize = 56;
const SHIFT: usize = 18; // 판에 따라 카드가 위아래로 움직이는 폭 (실측 -12)
const ICON_SCALE: f64 = 0.77; // 패널 아이콘 -> 주문 카드 아이콘
const MIN_SCORE: f64 = 0.75;
const MIN_MARGIN: f64 = 0.08;
const MIN_TICK: f64 = 0.65; // 빗금 표시: 있으면 0.9 이상, 없으면 0.4 미만
const ARROW_TIP: usize = 27; // 템플릿 위쪽에서 화살표 중심까지

/// 영업을 끝낼 때 지나는 화면.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Pause,
    End,
    Result,
    Reward,
    Claimed,
}

impl Screen {
    pub const ALL: [Screen; 5] = [Screen::Pause, Screen::End, Screen::Result, Screen::Reward, Screen::Claimed];

    pub fn region(self) -> Region {
        [PAUSE, DIALOG, RESULT, REWARD, CLAIMED][self as usize]
    }
}

macro_rules! png {
    ($name:literal) => {
        Img::decode(include_bytes!(concat!("../../assets/templates/", $name, ".png")))
    };
}

struct Icon {
    item: Item,
    template: Template,
    /// 시럽병 모양 (비치는 배경색을 빼기 위한 것)과 그 안의 색.
    bottle: Vec<bool>,
    tint: [f32; 3],
}

struct Art {
    icons: Vec<Icon>,
    tick: Template,
    remake: Template,
    screens: [Template; 5],
    money: Template,
    digits: Vec<Template>,
    counts: Vec<Template>,
    tickets: Vec<Template>,
    steps: [Template; 2],
    arrow: Template,
    lobby: [Template; 2],
}

/// 배경이 움직이는 화면은 흰 글자만 남는 최소 채널로 본다.
static ART: LazyLock<Art> = LazyLock::new(|| {
    let icons = [
        png!("orange"), png!("blue"), png!("green"), png!("small"), png!("medium"), png!("large"), png!("milk"), png!("ice"),
        png!("water"), png!("vanilla"), png!("hazelnut"), png!("caramel"), png!("snowtop"),
    ];
    let digits = [
        png!("_digit0"), png!("_digit1"), png!("_digit2"), png!("_digit3"), png!("_digit4"), png!("_digit5"), png!("_digit6"),
        png!("_digit7"), png!("_digit8"), png!("_digit9"),
    ];
    let counts = [
        png!("_count0"), png!("_count1"), png!("_count2"), png!("_count3"), png!("_count4"), png!("_count5"), png!("_count6"),
        png!("_count7"), png!("_count8"), png!("_count9"),
    ];
    let tickets = [
        png!("_ticket0"), png!("_ticket1"), png!("_ticket2"), png!("_ticket3"), png!("_ticket4"), png!("_ticket5"),
        png!("_ticket6"), png!("_ticket7"), png!("_ticket8"), png!("_ticket9"),
    ];
    Art {
        icons: Item::ALL
            .into_iter()
            .zip(icons)
            .map(|(item, img)| {
                let small = shrink(&img);
                let bottle = small.data.chunks_exact(3).map(|p| p.iter().max() > Some(&90)).collect::<Vec<_>>();
                Icon { item, template: Template::new(&small), tint: tint(&small, &bottle), bottle }
            })
            .collect(),
        tick: Template::new(&png!("_tick")),
        remake: Template::new(&png!("_remake")),
        screens: [png!("_pause"), png!("_end"), png!("_result"), png!("_reward"), png!("_claimed")]
            .map(|img| Template::new(&img.min())),
        money: Template::new(&png!("_money").min()),
        digits: digits.iter().map(|img| Template::new(&img.channel(0))).collect(),
        counts: counts.iter().map(|img| Template::new(&glyph(&img.channel(1)))).collect(),
        tickets: tickets.iter().map(|img| Template::new(&glyph(&img.channel(0)))).collect(),
        steps: [Template::new(&png!("_step1")), Template::new(&png!("_step2"))],
        arrow: Template::new(&arrow_mask(&png!("_arrow"))),
        lobby: [png!("_peak"), png!("_start")].map(|img| Template::new(&img.min())),
    }
});

/// 그림을 미리 읽어 둔다 (첫 판독이 늦지 않게).
pub fn warm_up() {
    LazyLock::force(&ART);
}

fn shrink(img: &Img) -> Img {
    let size = |n: usize| (n as f64 * ICON_SCALE).round_ties_even() as usize;
    resize_by(img, size(img.w), size(img.h), 1.0 / ICON_SCALE, 1.0 / ICON_SCALE)
}

/// 글자 하나를 높이 24로 맞춰 20칸 가운데에 놓는다 (폭 비율은 그대로).
fn glyph(gray: &Img) -> Img {
    let w = ((gray.w as f64 * 24.0 / gray.h as f64).round_ties_even() as usize).clamp(1, 20);
    let small = resize(gray, w, 24);
    let left = (20 - w) / 2;
    let mut out = Img::filled(20, 24, 1, 0);
    for y in 0..24 {
        out.data[y * 20 + left..y * 20 + left + w].copy_from_slice(&small.data[y * w..(y + 1) * w]);
    }
    out
}

/// 병 부분에서 채도로 가중한 평균 색의 (B, G, R) 비율.
fn tint(img: &Img, mask: &[bool]) -> [f32; 3] {
    let (mut sum, mut total) = ([0f32; 3], 0f32);
    for (p, _) in img.data.chunks_exact(3).zip(mask).filter(|(_, on)| **on) {
        let weight = f32::from(p[0].max(p[1]).max(p[2]) - p[0].min(p[1]).min(p[2]));
        for c in 0..3 {
            sum[c] += f32::from(p[c]) * weight;
        }
        total += weight;
    }
    let mean = sum.map(|s| s / total.max(1.0));
    let all = mean.iter().sum::<f32>().max(1.0);
    mean.map(|m| m / all)
}

/// 시럽은 병 모양이 같아서 색으로 구분한다. 애매하면 None.
fn which_syrup(win: &Img, (x, y): (usize, usize), matched: &Icon) -> Option<Item> {
    let seen = tint(&win.crop(x, y, matched.template.w, matched.template.h), &matched.bottle);
    let mut near: Vec<(f32, Item)> = ART
        .icons
        .iter()
        .filter(|i| i.item.syrup())
        .map(|i| (i.tint.iter().zip(seen).map(|(a, b)| (a - b).abs()).sum(), i.item))
        .collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    (near[0].0 < 0.6 * near[1].0).then_some(near[0].1)
}

#[derive(Debug, PartialEq, Eq)]
pub enum Slot {
    Item(Item),
    Empty,
    Unsure,
}

pub fn read_slot(win: &Img) -> Slot {
    // 카드가 반투명이라 빈 칸의 밝기는 배경에 따라 변한다. 재료마다 붙는 빗금으로 판정한다.
    if Scene::new(&win.crop(72, 6, 36, 54)).score(&ART.tick) < MIN_TICK {
        return Slot::Empty;
    }
    let scene = Scene::new(win);
    let mut ranked: Vec<_> = ART.icons.iter().map(|i| (scene.find_fast(&i.template), i)).collect();
    ranked.sort_by(|a, b| b.0.0.total_cmp(&a.0.0));
    let ((best, x, y), icon) = ranked[0];
    let rival = ranked[1..].iter().find(|(_, i)| !(icon.item.syrup() && i.item.syrup())).map_or(0.0, |r| r.0.0);
    if best < MIN_SCORE || best - rival < MIN_MARGIN {
        return Slot::Unsure;
    }
    if !icon.item.syrup() {
        return Slot::Item(icon.item);
    }
    which_syrup(win, (x, y), icon).map_or(Slot::Unsure, Slot::Item)
}

/// 첫 재료의 빗금 위치로 카드 높이를 맞춘다. 첫 재료가 없으면 None.
fn row_center(cards: &Img, row: usize) -> Option<usize> {
    let (cy, cx) = (SLOT_Y[row] - CARDS.1, SLOT_X[0] - CARDS.0);
    let top = cy - 40 - SHIFT; // 빗금은 칸 중심보다 40 위에서 시작한다
    let (score, _, y) = Scene::new(&cards.crop(cx + 18, top, 36, 32 + 2 * SHIFT)).find(&ART.tick);
    (score >= MIN_TICK).then_some(top + y + 40)
}

/// 카드 한 장의 재료. 하나라도 애매하면 None (일부만 읽고 만들지 않는다).
pub fn read_order(cards: &Img, row: usize) -> Option<Order> {
    let cy = row_center(cards, row)?;
    let mut items = Vec::new();
    for x in SLOT_X {
        let cx = x - CARDS.0;
        match read_slot(&cards.crop(cx - HALF_W, cy - HALF_H, 2 * HALF_W, 2 * HALF_H)) {
            Slot::Item(item) => items.push(item),
            Slot::Empty => break,
            Slot::Unsure => return None,
        }
    }
    let count = |f: fn(Item) -> bool| items.iter().filter(|i| f(**i)).count();
    let twice = items.iter().enumerate().any(|(k, i)| items[..k].contains(i));
    (count(Item::bean) == 1 && count(Item::cup) <= 1 && count(Item::syrup) <= 1 && !twice).then_some(items)
}

/// 1, 2, 또는 게임 화면이 아니면 None.
pub fn read_step(header: &Img) -> Option<u8> {
    let scene = Scene::new(header);
    let [one, two] = [0, 1].map(|i| scene.score(&ART.steps[i]));
    (one.max(two) >= 0.75).then_some(if two >= one { 2 } else { 1 })
}

pub fn is_remake_dialog(region: &Img) -> bool {
    Scene::new(region).score(&ART.remake) >= 0.75
}

pub fn is_screen(screen: Screen, region: &Img) -> bool {
    Scene::new(&region.min()).score(&ART.screens[screen as usize]) >= 0.75
}

/// 일정표가 모자라면 소모량이 빨간색이다.
pub fn lacks_tickets(region: &Img) -> bool {
    region.data.chunks_exact(3).filter(|p| i32::from(p[2]) - i32::from(p[0].max(p[1])) > 70).count() >= 15
}

/// 화살표의 연한 노란색만 남긴다 (금색 구간과 회색 배경은 빠진다).
fn arrow_mask(img: &Img) -> Img {
    img.map(|p| {
        let (b, g, r) = (i32::from(p[0]), i32::from(p[1]), i32::from(p[2]));
        u8::from(r > 236 && g > 222 && b > 140 && b < 232 && r - b > 25)
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bar {
    pub arrow: Option<usize>,
    pub top: usize,
    pub bottom: usize,
}

/// 타이밍 바가 있으면 화살표 위치와 금색 구간.
pub fn read_bar(img: &Img) -> Option<Bar> {
    let (mut gold, mut black, mut known) = (Vec::new(), 0, 0);
    let inside = 26..548; // 바의 둥근 양 끝은 뺀다
    for y in 0..img.h {
        let (mut sum, mut low, mut high) = ([0f64; 3], [255u8; 3], [0u8; 3]);
        for x in 83..91 {
            for (c, &v) in img.px(x, y).iter().enumerate() {
                sum[c] += f64::from(v);
                low[c] = low[c].min(v);
                high[c] = high[c].max(v);
            }
        }
        let mean = sum.map(|s| s / 8.0);
        let near = |color: [f64; 3], gap: f64| mean.iter().zip(color).all(|(a, b)| (a - b).abs() < gap);
        let is_black = mean.iter().all(|m| *m < 45.0);
        let is_gold = near([142.0, 202.0, 240.0], 24.0); // 화면에 따라 빨강이 226~254로 다르다
        let flat = (0..3).all(|c| high[c] - low[c] < 30);
        if is_gold {
            gold.push(y);
        }
        if inside.contains(&y) {
            black += usize::from(is_black);
            known += usize::from(flat && (is_black || is_gold || near([90.0, 135.0, 167.0], 22.0)));
        }
    }
    let n = inside.len() as f64;
    if (known as f64) / n < 0.93 || (black as f64) / n < 0.3 || gold.len() < 12 {
        return None;
    }
    let (top, bottom) = (gold[0], gold[gold.len() - 1]);
    if bottom - top + 1 > gold.len() + 6 {
        return None;
    }
    // 화살표는 위아래로만 움직인다 (왼쪽 끝이 늘 9). 좁게 찾아야 자주 읽는다
    let (score, _, y) = Scene::new(&arrow_mask(&img.crop(5, 0, 78, img.h))).find(&ART.arrow);
    Some(Bar { arrow: (score >= 0.6).then_some(y + ARROW_TIP), top, bottom })
}

/// 가장 닮은 숫자. 점수가 낮거나 다른 숫자와 비슷하면 None.
fn best_digit(cell: &Img, digits: &[Template], least: f64, margin: f64) -> Option<u32> {
    let scene = Scene::new(cell);
    let mut ranked: Vec<(f64, u32)> = digits.iter().zip(0..).map(|(t, d)| (scene.score(t), d)).collect();
    ranked.sort_by(|a, b| b.0.total_cmp(&a.0));
    (ranked[0].0 >= least && ranked[0].0 - ranked[1].0 >= margin).then_some(ranked[0].1)
}

/// 우상단 점수. 숫자는 오른쪽 정렬이고, 지폐 아이콘 위치로 자릿수를 안다.
/// 한 자리라도 애매하면 None (잘린 숫자를 점수로 착각하지 않는다).
pub fn read_score(img: &Img) -> Option<u32> {
    let gray = img.min(); // 노란 빛 효과는 파랑이 낮아 가장 덜 번진다
    let mut best = (0.0, 0);
    for n in 1..=5usize {
        let x = (1843 - SCORE.0 + 63) - 21 * n;
        let left = x.saturating_sub(3);
        let right = (x + 24).min(gray.w);
        let score = Scene::new(&gray.crop(left, 10, right - left, gray.h - 10)).score(&ART.money);
        if score >= best.0 {
            best = (score, n);
        }
    }
    if best.0 < 0.6 {
        return None;
    }
    (0..best.1).rev().try_fold(0, |all, k| {
        let right = 163.5 - 21.0 * k as f64;
        let from = (right - 21.0).round_ties_even() as usize - 3;
        let to = (right.round_ties_even() as usize + 3).min(gray.w);
        Some(all * 10 + best_digit(&gray.crop(from, 2, to - from, 38), &ART.digits, 0.6, 0.04)?)
    })
}

/// 보상 화면의 (고른 상자, 번 상자). 한 글자라도 애매하면 None.
pub fn read_count(img: &Img) -> Option<(u32, u32)> {
    let gray = img.channel(1);
    let parts = blobs(&gray, 120, 30);
    // 전체가 가운데 정렬이라 "1/50"처럼 자릿수가 다르면 빗금이 한 글자의 반만큼 밀린다
    let slash: Vec<usize> =
        (0..parts.len()).filter(|&i| parts[i].3 >= 27 && (108..=172).contains(&(2 * parts[i].0 + parts[i].2))).collect();
    let [slash] = slash[..] else { return None };
    let mut sides = [(0, 0); 2]; // (자릿수, 값)
    for (i, &(x, y, w, h)) in parts.iter().enumerate() {
        if i == slash {
            continue;
        }
        if !(19..=26).contains(&h) || w > 18 {
            return None;
        }
        let digit = best_digit(&glyph(&gray.crop(x, y, w, h)), &ART.counts, 0.7, 0.08)?;
        let side = &mut sides[usize::from(x > parts[slash].0)];
        *side = (side.0 + 1, side.1 * 10 + digit);
    }
    let [(a, picked), (b, earned)] = sides;
    ((1..=2).contains(&a) && (1..=2).contains(&b) && 1 <= picked && picked <= earned && earned <= 50).then_some((picked, earned))
}

/// 영업을 시작하기 전 화면인지 (제목과 "제조 시작" 버튼).
pub fn is_lobby(title: &Img, button: &Img) -> bool {
    [title, button].iter().zip(&ART.lobby).all(|(img, t)| Scene::new(&img.min()).score(t) >= 0.75)
}

/// 남은 일정표 "50/300"의 앞 숫자. 왼쪽에 일정표 그림이 붙어 있다. 한 글자라도 애매하면 None.
pub fn read_tickets(img: &Img) -> Option<u32> {
    let gray = img.min();
    let parts = blobs(&gray, 90, 12);
    // 빗금: 위쪽은 오른쪽에, 아래쪽은 왼쪽에 치우친다
    let slanted = |&(x, y, w, h): &Region| {
        let middle = |rows: std::ops::Range<usize>| {
            let (mut sum, mut n) = (0.0, 0.0);
            for (i, j) in rows.flat_map(|j| (x..x + w).map(move |i| (i, j))) {
                let v = f64::from(gray.px(i, j)[0].saturating_sub(60));
                (sum, n) = (sum + v * (i - x) as f64, n + v);
            }
            if n > 0.0 { sum / n } else { 0.0 }
        };
        (20..=27).contains(&h) && (5..=13).contains(&w) && middle(y..y + h / 4) - middle(y + h - h / 4..y + h) > w as f64 * 0.45
    };
    let slash: Vec<usize> = (0..parts.len()).filter(|i| slanted(&parts[*i])).collect();
    let [slash] = slash[..] else { return None };
    let digit = |&(x, y, w, h): &Region| {
        if !(15..=24).contains(&h) || w > 16 {
            return None;
        }
        best_digit(&glyph(&gray.crop(x, y, w, h)), &ART.tickets, 0.6, 0.12)
    };
    // 빗금에서 왼쪽으로 한 글자씩. 일정표 그림과는 글자 사이보다 넓게 떨어져 있다
    let (mut left, mut value, mut ten) = (parts[slash].0 + 2, 0, 1);
    for part in parts[..slash].iter().rev() {
        if left.saturating_sub(part.0 + part.2) > 7 {
            break;
        }
        (value, left) = (value + digit(part)? * ten, part.0);
        ten *= 10;
    }
    let limit = parts[slash + 1..].iter().try_fold(0, |all, p| Some(all * 10 + digit(p)?))?;
    (ten > 1 && ten <= 1000 && limit >= 10).then_some(value)
}

/// limit 보다 밝고 least 보다 넓은 덩어리들의 (x, y, w, h), 왼쪽부터.
fn blobs(gray: &Img, limit: u8, least: usize) -> Vec<Region> {
    let mut seen: Vec<bool> = gray.data.iter().map(|v| *v <= limit).collect();
    let mut out = Vec::new();
    for start in 0..seen.len() {
        if std::mem::replace(&mut seen[start], true) {
            continue;
        }
        let (mut todo, mut area) = (vec![start], 0);
        let (mut x0, mut y0, mut x1, mut y1) = (usize::MAX, usize::MAX, 0, 0);
        while let Some(i) = todo.pop() {
            let (x, y) = (i % gray.w, i / gray.w);
            area += 1;
            (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
            for ny in y.saturating_sub(1)..(y + 2).min(gray.h) {
                for nx in x.saturating_sub(1)..(x + 2).min(gray.w) {
                    let k = ny * gray.w + nx;
                    if !std::mem::replace(&mut seen[k], true) {
                        todo.push(k);
                    }
                }
            }
        }
        if area > least {
            out.push((x0, y0, x1 - x0 + 1, y1 - y0 + 1));
        }
    }
    out.sort();
    out
}

/// "다음" 글자가 밝으면 누를 수 있다 (밝기 상위 3% 지점).
pub fn next_enabled(region: &Img) -> bool {
    let mut light: Vec<u8> = region.data.chunks_exact(3).map(|p| p[0].max(p[1]).max(p[2])).collect();
    light.sort_unstable();
    let at = (light.len() - 1) as f64 * 0.97;
    let (low, high) = (f64::from(light[at.floor() as usize]), f64::from(light[at.ceil() as usize]));
    low + (high - low) * at.fract() > 170.0
}

pub fn name_of(order: Option<&[Item]>) -> String {
    order.map_or("-".into(), |o| o.iter().map(|i| i.korean()).collect::<Vec<_>>().join(" + "))
}

#[cfg(test)]
pub fn icon_template(item: Item) -> &'static Template {
    &ART.icons[item as usize].template
}
