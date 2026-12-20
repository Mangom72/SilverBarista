use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use eframe::egui;

use crate::game::*;
use crate::image::{Img, resize};
use crate::lang::{EN, Lang, tr};
use crate::logic::*;
use crate::look::{View, coffee_rgba, comma};
use crate::settings::*;
use crate::vision::{self as v, Bar, Item, Item::*, Order, Region, Screen};
use crate::win::{Key, find_silver_palace};
use crate::{shell, ui, update};

// ---------------------------------------------------------------- 화면 인식

fn samples() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../tests/samples")
}

fn load(name: &str) -> Img {
    convert(::image::open(samples().join(name)).unwrap().to_rgb8())
}

fn convert(img: ::image::RgbImage) -> Img {
    let (w, h) = img.dimensions();
    Img::new(w as usize, h as usize, 3, img.pixels().flat_map(|p| [p[2], p[1], p[0]]).collect())
}

/// 실제로는 1440p 화면을 줄여서 본다. 그때처럼 한 번 키웠다 줄인 것도 같이 확인한다.
fn sample(n: u32) -> [Img; 2] {
    let img = ::image::open(samples().join(format!("{n}.webp"))).unwrap().to_rgb8();
    let big = ::image::imageops::resize(&img, 2560, 1440, ::image::imageops::FilterType::Triangle);
    [convert(img), resize(&convert(big), 2000, 1125)]
}

fn cut(img: &Img, (x, y, w, h): Region) -> Img {
    img.crop(x, y, w, h)
}

fn a() -> Order {
    vec![Orange, Medium]
}

fn b() -> Order {
    vec![Green, Vanilla]
}

fn c() -> Order {
    vec![Blue]
}

#[test]
fn reads_samples() {
    for (n, step, next, first, second) in
        [(1, 2, true, Some(a()), Some(b())), (2, 1, false, None, Some(a())), (3, 2, true, Some(a()), None)]
    {
        for f in sample(n) {
            let cards = cut(&f, v::CARDS);
            assert_eq!(v::read_step(&cut(&f, v::HEADER)), Some(step), "{n}");
            assert_eq!(v::next_enabled(&cut(&f, v::NEXT)), next, "{n}");
            assert_eq!((v::read_order(&cards, 0), v::read_order(&cards, 1)), (first.clone(), second.clone()), "{n}");
        }
    }
    for f in sample(4) {
        assert!(v::is_remake_dialog(&cut(&f, v::DIALOG)));
        assert_eq!(v::read_step(&cut(&f, v::HEADER)), None);
    }
}

#[test]
fn reads_scores() {
    for (n, want) in [(1, Some(828)), (2, Some(828)), (3, Some(456)), (4, None), (5, Some(4890))] {
        for f in sample(n) {
            assert_eq!(v::read_score(&cut(&f, v::SCORE)), want, "{n}");
        }
    }
    // 게임에서 캡처한 빛 효과. 가려졌거나 굴러가는 숫자는 틀리지 말고 None.
    let mut count = 0;
    for file in std::fs::read_dir(samples().join("score")).unwrap() {
        let name = file.unwrap().file_name().into_string().unwrap();
        let parts: Vec<&str> = name.trim_end_matches(".png").split('_').collect();
        let want = if parts[0] == "none" { None } else { Some(parts[1].parse().unwrap()) };
        assert_eq!(v::read_score(&load(&format!("score/{name}"))), want, "{name}");
        count += 1;
    }
    assert!(count > 30);
}

#[test]
fn reads_bar() {
    for n in 1..5 {
        for f in sample(n) {
            assert_eq!(v::read_bar(&cut(&f, v::BAR)), None, "{n}");
        }
    }
    for f in sample(5) {
        let bar = v::read_bar(&cut(&f, v::BAR)).unwrap();
        assert!(bar.arrow.unwrap().abs_diff(182) <= 2 && bar.top.abs_diff(161) <= 2 && bar.bottom.abs_diff(216) <= 2, "{bar:?}");
    }
    // 게임에서 캡처한 바. 금색이 위의 화면보다 밝다.
    for (name, arrow) in [("bar_a.png", 420), ("bar_b.png", 398)] {
        let bar = v::read_bar(&load(name)).unwrap();
        assert!(bar.arrow.unwrap().abs_diff(arrow) <= 2 && bar.top.abs_diff(372) <= 2 && bar.bottom.abs_diff(428) <= 2, "{bar:?}");
    }
}

#[test]
fn tells_exit_screens_apart() {
    let name = |n| match n {
        6 => Some(Screen::Pause),
        7 => Some(Screen::End),
        8 => Some(Screen::Result),
        9 | 10 => Some(Screen::Reward),
        11 => Some(Screen::Claimed),
        _ => None,
    };
    for n in 1..12 {
        for f in sample(n) {
            let got: Vec<Screen> = Screen::ALL.into_iter().filter(|s| v::is_screen(*s, &cut(&f, s.region()))).collect();
            assert_eq!(got, name(n).into_iter().collect::<Vec<_>>(), "{n}");
            if n > 5 {
                assert_eq!(v::read_step(&cut(&f, v::HEADER)), None);
                assert!(!v::is_remake_dialog(&cut(&f, v::DIALOG)));
                assert_eq!(v::read_bar(&cut(&f, v::BAR)), None);
            }
        }
    }
}

#[test]
fn reads_reward_screen() {
    assert_eq!(v::read_count(&load("count_26_27.png")), Some((26, 27)));
    assert_eq!(v::read_count(&load("count_1_50.png")), Some((1, 50)));
    for n in 1..12 {
        for f in sample(n) {
            let want = [(9, (1, 1)), (10, (6, 6))].iter().find(|(k, _)| *k == n).map(|(_, x)| *x);
            assert_eq!(v::read_count(&cut(&f, v::COUNT)), want, "{n}");
        }
    }
    for f in sample(9) {
        assert!(v::lacks_tickets(&cut(&f, v::COST))); // 빨간 2
    }
    for f in sample(10) {
        assert!(!v::lacks_tickets(&cut(&f, v::COST))); // 흰 12
    }
}

#[test]
fn reads_start_screen() {
    let [title, start] = ["lobby_title.png", "lobby_start.png"].map(load);
    assert!(v::is_lobby(&title, &start));
    for n in 1..12 {
        for f in sample(n) {
            assert!(!v::is_lobby(&cut(&f, v::PEAK), &cut(&f, v::START)), "{n}");
            assert_eq!(v::read_tickets(&cut(&f, v::TICKETS)), None, "{n}");
        }
    }
    // 게임에서 캡처한 숫자. 다른 장수는 이 숫자들로 만든다.
    for n in [51, 86, 59, 1] {
        assert_eq!(v::read_tickets(&load(&format!("tickets_{n}.png"))), Some(n));
    }
    let real = load("tickets_51.png").min();
    for (text, want) in [("0", 0), ("2", 2), ("27", 27), ("48", 48), ("69", 69), ("135", 135), ("240", 240), ("298", 298), ("300", 300)] {
        let mut img = Img::filled(v::TICKETS.2, v::TICKETS.3, 3, 12);
        let mut x = 128;
        let mut put = |glyph: &Img| {
            x -= glyph.w + 2;
            for (j, i) in (0..glyph.h).flat_map(|j| (0..glyph.w).map(move |i| (j, i))) {
                let at = ((j + 11) * img.w + x + i) * 3;
                img.data[at..at + 3].fill(glyph.px(i, j)[0].max(12));
            }
        };
        "300".chars().rev().for_each(|c| put(&ticket_digit(c)));
        put(&real.crop(77, 10, 11, 25));
        text.chars().rev().for_each(|c| put(&ticket_digit(c)));
        assert_eq!(v::read_tickets(&img), Some(want), "{text}");
    }
}

fn ticket_digit(c: char) -> Img {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("../assets/templates/_ticket{c}.png"));
    let img = Img::decode(&std::fs::read(path).unwrap()).channel(0);
    let w = (img.w as f64 * 18.0 / img.h as f64).round() as usize;
    resize(&img, w, 18)
}

#[test]
fn reads_moved_and_third_cards() {
    // 실제로 못 읽었던 화면 (카드가 12픽셀 위). 저장 당시 영역은 y=230부터였다.
    let real = load("bean_only_card.png");
    let mut pad = Img::filled(v::CARDS.2, v::CARDS.3, 3, 20);
    let at = (230 - v::CARDS.1) * pad.w * 3;
    pad.data[at..at + real.data.len()].copy_from_slice(&real.data);
    assert_eq!((v::read_order(&pad, 0), v::read_order(&pad, 1)), (Some(vec![Orange]), None));
    let [f, _] = sample(1);
    for dy in (-16i32..17).step_by(4) {
        let (x, y, w, h) = v::CARDS;
        let cards = f.crop(x, (y as i32 + dy) as usize, w, h);
        assert_eq!((v::read_order(&cards, 0), v::read_order(&cards, 1)), (Some(a()), Some(b())), "{dy}");
    }
    // 1번은 완료 문구, 2번은 완료 연출, 3번이 다음 주문.
    let cards = load("third_card.png");
    assert_eq!([0, 1, 2].map(|row| v::read_order(&cards, row)), [None, None, Some(vec![Green, Milk])]);
    assert_eq!(v::read_order(&cut(&f, v::CARDS), 2), None);
    assert_eq!(v::read_order(&Img::filled(v::CARDS.2, v::CARDS.3, 3, 0), 0), None);
}

#[test]
fn saves_and_loads_png() {
    let img = load("third_card.png");
    let path = temp().join("a.png");
    img.save(&path).unwrap();
    assert_eq!(Img::decode(&std::fs::read(path).unwrap()), img);
}

// ---------------------------------------------------------------- 판단

fn feed(mut chooser: Chooser, frames: &[[Option<Order>; 3]]) -> Option<(usize, Order, Why)> {
    frames.iter().enumerate().find_map(|(i, f)| chooser.push(f.clone(), i as f64 * 0.1).map(|(order, why)| (i, order, why)))
}

#[test]
fn chooses_the_next_order() {
    let (a, b, c) = (Some(a()), Some(b()), Some(c()));
    let new = |made: &Option<Order>, cached: &Option<Order>| Chooser::new(made.clone(), cached.clone());
    let of = |x: [&Option<Order>; 3]| x.map(Clone::clone);
    let many = |x: [&Option<Order>; 3]| vec![of(x); 20];
    let got = |r: Option<(usize, Order, Why)>| r.map(|(i, o, w)| (i, Some(o), w));
    let no = &None;
    assert_eq!(got(feed(new(&a, &b), &many([no, &b, no]))), Some((1, b.clone(), Why::Cached)));
    assert_eq!(got(feed(new(&a, &b), &many([no, no, no]))), Some((1, b.clone(), Why::Cached)));
    assert_eq!(got(feed(new(&a, no), &[many([no, no, no])[..3].to_vec(), many([no, &b, no])].concat())).unwrap().1, b);
    assert_eq!(got(feed(new(no, no), &many([&a, no, no]))).unwrap().1, a);
    // 완료된 카드 두 장이 남아 있으면 3번 칸이 다음 주문이다.
    assert_eq!(got(feed(new(&a, no), &many([no, &a, &c]))), Some((1, c.clone(), Why::Third)));
    assert_eq!(got(feed(new(&a, no), &many([no, no, &c]))), Some((1, c.clone(), Why::Third)));
    assert_eq!(got(feed(new(&a, no), &many([no, &a, &a]))), Some((1, a.clone(), Why::Third))); // 같은 주문이 또 나옴
    assert_eq!(got(feed(new(&a, no), &[of([no, &a, &c]), of([no, &c, no])])), Some((1, c.clone(), Why::Second))); // 당겨지는 중
    assert_eq!(got(feed(new(&a, no), &many([no, &b, &c]))).unwrap().1, b);
    assert_eq!(got(feed(new(&a, &b), &many([no, no, &c]))).unwrap().1, b); // 미리 읽은 것이 먼저
    // 실패하면 1번을 다시 만든다. 완료 반영이 늦은 것은 실패가 아니다.
    let (i, order, why) = got(feed(new(&a, &b), &many([&a, &b, no]))).unwrap();
    assert!(i >= 6 && order == a && why == Why::Retry);
    assert_eq!(got(feed(new(&a, &b), &[many([&a, &b, no])[..3].to_vec(), many([no, &b, no])].concat())).unwrap().1, b);
    // 다른 카드의 판독이 흔들려도 기다리지 않는다.
    assert_eq!(got(feed(new(&a, no), &[of([&c, &b, no]), of([&c, no, no])])), Some((1, c, Why::First)));
}

#[test]
fn peeks_only_at_the_real_next_order() {
    let mut p = Peek::new(&b());
    for _ in 0..3 {
        p.push(None, Some(b()));
    }
    assert_eq!(p.order, None);
    for _ in 0..2 {
        p.push(Some(b()), Some(c()));
    }
    assert_eq!(p.order, Some(c()));
}

/// 0.15초마다 읽는다. (멈춘 시점, 마지막 점수)
fn gate(target: u32, reads: &[(i32, usize)]) -> (Option<usize>, Option<u32>) {
    let mut g = ScoreGate::default();
    let reads = reads.iter().flat_map(|(x, n)| vec![u32::try_from(*x).ok(); *n]);
    for (i, x) in reads.enumerate() {
        g.push(x, Some(target), i as f64 * 0.15);
        if g.hit {
            return (Some(i), g.value);
        }
    }
    (None, g.value)
}

#[test]
fn stops_at_the_target_score() {
    assert_eq!(gate(1000, &[(0, 3), (400, 1), (800, 1), (1010, 1), (-1, 1), (1010, 2)]), (Some(8), Some(1010)));
    assert_eq!(gate(1000, &[(0, 3), (900, 1), (1010, 1), (1300, 1), (1600, 1)]), (Some(6), Some(1600)));
    // 잠깐 잘못 읽은 값
    assert_eq!(gate(5000, &[(0, 3), (400, 1), (9400, 2), (400, 1), (450, 1), (-1, 1), (480, 1)]), (None, Some(480)));
    assert_eq!(gate(25500, &[(14160, 3), (14460, 1), (14160, 3)]), (None, Some(14160)));
    // 실제로 240에 갇혔던 경우: 한참 못 읽다가 10110이 보인다.
    assert_eq!(gate(25500, &[(240, 3), (-1, 50), (10110, 3)]), (None, Some(10110)));
    // 이미 넘긴 판에서 다시 시작하면 계속한다.
    assert_eq!(gate(1000, &[(1200, 4), (1300, 1), (1400, 1), (1500, 1)]), (None, Some(1500)));
    assert_eq!(gate(1000, &[(1200, 4), (0, 3), (500, 1), (1100, 3)]), (Some(10), Some(1100)));
}

/// 60fps 영상이 늦게 보이고 입력도 늦게 닿는 가상 게임에서 금색에 맞는 비율.
fn bar_rate(delay: f64, speeds: &[f64], drift: f64, every: f64) -> f64 {
    let (mut hit, mut all, mut seed) = (0, 0, 1u64);
    let mut random = || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) as f64 / (1u64 << 31) as f64
    };
    for &speed in speeds {
        for zone in [120.0, 190.0, 300.0, 450.0] {
            for _ in 0..40 {
                let phase = random() * 1000.0;
                let arrow = |t: f64| 37.0 + 500.0 - ((phase + speed * t).rem_euclid(1000.0) - 500.0).abs();
                let center = |t: f64| zone + drift * t.sin();
                let (mut aim, mut t) = (BarAim::new(BAR_LAG), 0.0);
                all += 1;
                while t < 20.0 {
                    let shown = ((t - delay * 0.65) * 60.0).floor() / 60.0;
                    let c = center(shown);
                    if let Some(wait) = aim.push(t, arrow(shown).round(), (c - 28.0).round(), (c + 28.0).round()) {
                        let real = t + wait + delay * 0.35;
                        hit += i32::from((arrow(real) - center(real)).abs() <= 28.0);
                        break;
                    }
                    t += every * (0.6 + random() * 0.8);
                }
            }
        }
    }
    f64::from(hit) / f64::from(all)
}

#[test]
fn presses_in_the_gold_zone() {
    assert!(bar_rate(0.07, &[200.0, 400.0], 0.0, 0.015) >= 0.97);
    assert!(bar_rate(0.07, &[600.0, 800.0], 0.0, 0.015) >= 0.97);
    assert!(bar_rate(0.05, &[200.0, 400.0, 600.0], 0.0, 0.015) >= 0.95);
    assert!(bar_rate(0.09, &[200.0, 400.0, 600.0], 0.0, 0.015) >= 0.95);
    assert!(bar_rate(0.07, &[300.0, 600.0], 60.0, 0.015) >= 0.95);
    // 화면을 읽는 간격이 길어져도
    let slow = [0.03, 0.04, 0.05, 0.06].map(|every| bar_rate(0.07, &[200.0, 300.0, 400.0], 0.0, every));
    assert!(slow.iter().all(|r| *r >= 0.95), "{slow:?}");
}

// ---------------------------------------------------------------- 설정과 언어

#[test]
fn carries_licenses() {
    std::fs::create_dir_all(&*crate::app::DATA).unwrap();
    let text = std::fs::read_to_string(crate::app::licenses().unwrap()).unwrap();
    for part in ["Mangom72", "SIL OPEN FONT LICENSE", "Emil Ernerfeldt", "Apache License"] {
        assert!(text.contains(part), "{part}");
    }
}

/// 테스트마다 새 폴더.
fn temp() -> PathBuf {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let dir = std::env::temp_dir().join(format!("silverbarista-test-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::SeqCst)));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn settings(change: impl FnOnce(&mut Data)) -> Settings {
    let mut s = Settings::load(temp().join("settings.json"));
    s.data.lang = Lang::Ko;
    change(&mut s.data);
    s
}

#[test]
fn keeps_settings() {
    let path = temp().join("settings.json");
    let mut s = Settings::load(path.clone());
    assert_eq!((&s.data, s.chosen), (&Data::default(), false));
    s.set(Data { tickets: 240, key_quit: 0, widget_right: false, ..s.data.clone() }).unwrap();
    let again = Settings::load(path.clone());
    assert_eq!((again.data.tickets, again.data.key_quit, again.data.widget_right, again.chosen), (240, 0, false, false));
    s.pick("game.exe").unwrap();
    let again = Settings::load(path);
    assert_eq!((again.data, again.chosen), (s.data, true));
}

#[test]
fn reads_settings_of_version_1() {
    let path = temp().join("settings.json");
    let old = r#"{"lang": "en", "window": "geforcenow.exe", "target_on": false, "tickets": 104, "auto_exit": true,
        "widget": true, "widget_pos": "left", "key_toggle": "F8", "key_quit": "", "dry": true}"#;
    std::fs::write(&path, old).unwrap();
    let s = Settings::load(path);
    assert!(s.chosen);
    let want = Data { lang: Lang::En, target_on: false, tickets: 104, widget_right: false, key_quit: 0, dry: true, ..Data::default() };
    assert_eq!(s.data, want);
}

#[test]
fn rejects_bad_settings() {
    let mut s = settings(|_| ());
    let old = s.data.clone();
    for change in [
        |d: &mut Data| d.tickets = 1,
        |d: &mut Data| d.tickets = 1001,
        |d: &mut Data| d.key_toggle = 0,
        |d: &mut Data| d.key_quit = 8,
        |d: &mut Data| d.window = "a.txt".into(),
    ] {
        let mut new = old.clone();
        change(&mut new);
        assert!(s.set(new).is_err());
    }
    assert!(s.pick("").is_err());
    assert_eq!(s.data, old);
    let path = temp().join("settings.json");
    for text in ["{", "[]", r#"{"tickets": "x", "key_toggle": "F9", "widget": 1, "window": "A.EXE", "old": 1}"#] {
        std::fs::write(&path, text).unwrap();
        let s = Settings::load(path.clone());
        assert_eq!((s.data, s.chosen), (Data::default(), false), "{text}");
    }
}

#[test]
fn counts_rewards() {
    // 672점 -> 1개, 1704점 -> 3개, 3428점 -> 6개는 실제 결과 화면
    assert_eq!([None, Some(672), Some(1704), Some(3428), Some(30000)].map(boxes_of), [0, 1, 3, 6, 50]);
    assert_eq!(settings(|d| d.tickets = 59).data.boxes(), 29);
    for (now, up, down) in [(57, 58, 56), (58, 60, 56), (3, 4, 2), (2, 4, 2), (999, 1000, 998), (1000, 1000, 998)] {
        assert_eq!((step_tickets(now, true), step_tickets(now, false)), (up, down), "{now}");
    }
    assert_eq!([0, 999, 1000, 1234567].map(comma), ["0", "999", "1,000", "1,234,567"]);
}

#[test]
fn explains_the_goal() {
    let hint = |change: fn(&mut Data)| ui::hint(&settings(change).data);
    assert!(hint(|d| d.tickets = 59).contains("일정표 58장 (1장 남음) · 상자 29개 · 14,500점 · 보상 58,000"));
    assert!(hint(|_| ()).contains("일정표 100장 · 상자 50개"));
    assert!(hint(|d| d.tickets = 102).contains("2판"));
    assert!(hint(|d| (d.tickets, d.auto_exit) = (102, false)).contains("일정표 100장 (2장 남음) · 상자 50개"));
    assert_eq!(hint(|d| d.target_on = false), "목표 없이 계속 만듭니다.");
}

fn hangul(text: &str) -> bool {
    text.chars().any(|c| ('가'..='힣').contains(&c))
}

/// 코드에 있는 한국어 문구 중 화면에 나오는 것은 모두 번역돼 있어야 한다.
#[test]
fn translates_every_text() {
    let known: HashSet<&str> = EN.iter().map(|(ko, _)| *ko).collect();
    let mut used: HashSet<String> = Mode::ALL.iter().map(|m| m.korean().into()).collect();
    used.extend(Item::ALL.iter().map(|i| i.korean().to_string()));
    used.extend(Why::ALL.iter().map(|w| w.korean().to_string()));
    for source in [include_str!("main.rs"), include_str!("game.rs"), include_str!("settings.rs"), include_str!("ui.rs"), include_str!("shell.rs"), include_str!("look.rs")] {
        for line in source.lines().map(|line| line.split("//").next().unwrap_or("").trim()) {
            // 설명과, 한국어로만 남기는 실행 기록은 뺀다
            let logged = ["log!(", "let how", "let score", ".expect(", "Some(Why"].iter().any(|s| line.starts_with(s));
            if !logged && !line.contains(" 실패") && !line.contains("오류: ") {
                used.extend(line.split('"').skip(1).step_by(2).filter(|t| hangul(t)).map(String::from));
            }
        }
    }
    let missing: Vec<&String> = used.iter().filter(|t| !known.contains(t.as_str()) && *t != "언어 / Language" && *t != "정지").collect();
    assert!(used.len() > 70 && missing.is_empty(), "{missing:?}");
    let names = |text: &str| text.split('{').skip(1).filter_map(|t| t.split('}').next()).map(String::from).collect::<HashSet<_>>();
    for (ko, en) in EN {
        assert_eq!(names(ko), names(en), "{ko}");
        assert!(!hangul(en), "{en}");
    }
}

#[test]
fn finds_silver_palace() {
    let find = |list: &[(&str, &str)]| {
        let list: Vec<(String, String)> = list.iter().map(|(e, t)| (e.to_string(), t.to_string())).collect();
        find_silver_palace(&list).map(String::from)
    };
    let gfn = ("geforcenow.exe", "GeForce NOW");
    assert_eq!(find(&[gfn, ("silverpalace-win64-shipping.exe", "x")]).as_deref(), Some("silverpalace-win64-shipping.exe"));
    assert_eq!(find(&[gfn, ("client.exe", "Silver Palace")]).as_deref(), Some("client.exe"));
    assert_eq!(find(&[("chrome.exe", "Silver Palace 공략 - Chrome"), gfn]), None);
}

#[test]
fn updates_only_to_newer_releases() {
    let hash = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"; // "abc"의 SHA-256
    assert_eq!(update::sha256(b"abc").as_deref(), Some(hash));
    let json = |tag: &str, host: &str, digest: &str| {
        format!(
            r#"{{"tag_name": "{tag}", "assets": [{{"name": "other.zip"}}, {{"name": "SilverBarista.exe", "digest": "{digest}",
            "browser_download_url": "https://{host}/Mangom72/SilverBarista/releases/download/{tag}/SilverBarista.exe"}}]}}"#
        )
    };
    let (git, good) = ("github.com", format!("sha256:{hash}"));
    let find = |text: String| update::newer(text.as_bytes(), "2.1.0").map(|r| r.version);
    assert_eq!(find(json("v2.1.1", git, &good)).as_deref(), Some("2.1.1"));
    assert_eq!(find(json("v2.10.0", git, &good)).as_deref(), Some("2.10.0"));
    for bad in [
        json("v2.1.0", git, &good),
        json("v2.0.9", git, &good),
        json("v3", git, &good),
        json("v3.0.0", "example.com", &good),
        json("v3.0.0", git, "sha256:12"),
        json("v3.0.0", git, ""),
        "{".into(),
    ] {
        assert_eq!(find(bad.clone()), None, "{bad}");
    }
}

#[test]
fn replaces_the_exe_only_with_a_checked_file() {
    let exe = temp().join("a.exe");
    std::fs::write(&exe, "MZ old").unwrap();
    let new = b"MZ new";
    assert!(update::install(&exe, new, &"0".repeat(64)).is_err());
    assert!(update::install(&exe, b"html", &update::sha256(b"html").unwrap()).is_err());
    assert_eq!(std::fs::read(&exe).unwrap(), b"MZ old");
    update::install(&exe, new, &update::sha256(new).unwrap()).unwrap();
    assert_eq!((std::fs::read(&exe).unwrap(), std::fs::read(exe.with_extension("old")).unwrap()), (new.to_vec(), b"MZ old".to_vec()));
    assert!(!exe.with_extension("new").exists());
}

// ---------------------------------------------------------------- 진행

/// 입력을 보내지 않는 가짜 게임. 시계도 가짜라 바로 끝난다.
struct Fake {
    clock: f64,
    /// None 이면 만드는 화면, 아니면 영업 종료 중의 화면
    at: Option<Screen>,
    step: Option<u8>,
    /// 완성한 잔 수
    made: usize,
    space_works: bool,
    click_works: bool,
    has_dialog: bool,
    dialog: bool,
    /// 스노우탑 바: 이 시각까지 떠 있다
    bar_until: f64,
    bar_next: bool,
    /// 판마다 3초 뒤에 보일 점수
    scores: Vec<u32>,
    round_start: f64,
    /// 판이 저절로 끝나는 시각 (판 시작부터)
    ends_after: f64,
    tickets: u32,
    earned: Option<u32>,
    picked: u32,
    readable: bool,
    /// 시작 화면에 보이는 남은 일정표. 시작하면 None
    lobby: Option<u32>,
    red: bool,
    claim_works: bool,
    stop_at: Option<Pos>,
    log: Vec<&'static str>,
}

impl Fake {
    fn new() -> Self {
        Fake {
            clock: 0.0,
            at: None,
            step: Some(1),
            made: 0,
            space_works: true,
            click_works: true,
            has_dialog: true,
            dialog: false,
            bar_until: 0.0,
            bar_next: false,
            scores: vec![0],
            round_start: 0.0,
            ends_after: f64::INFINITY,
            tickets: 50,
            earned: None,
            picked: 1,
            readable: true,
            lobby: None,
            red: false,
            claim_works: true,
            stop_at: None,
            log: Vec::new(),
        }
    }

    fn card(&self, n: usize) -> Option<Order> {
        Some([a(), b(), c()][n % 3].clone())
    }

    fn next(&mut self) {
        if self.step == Some(1) {
            self.step = Some(2);
        } else if self.step == Some(2) {
            self.made += 1;
            if std::mem::take(&mut self.bar_next) {
                (self.step, self.bar_until) = (None, self.clock + 1.0);
            } else {
                self.step = Some(1);
            }
        }
    }

    fn tick(&mut self) {
        self.clock += 0.005;
        if self.at.is_none() && self.clock - self.round_start > self.ends_after {
            (self.at, self.ends_after) = (Some(Screen::Result), f64::INFINITY);
        }
        if self.bar_until > 0.0 && self.clock > self.bar_until {
            (self.step, self.bar_until) = (Some(1), 0.0);
        }
        assert!(self.clock < 3000.0, "끝나지 않음: {:?}", self.log);
    }
}

impl World for Fake {
    fn now(&self) -> f64 {
        self.clock
    }

    fn sleep(&mut self, sec: f64) -> Run<()> {
        self.clock += sec;
        Ok(())
    }

    fn grab(&mut self, (_, _, w, h): Region) -> Run<Img> {
        self.tick();
        Ok(Img::filled(w, h, 3, 0))
    }

    fn step(&mut self) -> Run<Option<u8>> {
        self.tick();
        Ok(if self.at.is_none() && !self.dialog && self.lobby.is_none() { self.step } else { None })
    }

    fn bar(&mut self) -> Run<Option<Bar>> {
        self.tick();
        Ok((self.clock < self.bar_until).then_some(Bar { arrow: Some(100), top: 80, bottom: 120 }))
    }

    fn dialog(&mut self) -> Run<bool> {
        self.tick();
        Ok(self.dialog)
    }

    fn lobby(&mut self) -> Run<bool> {
        self.tick();
        Ok(self.lobby.is_some())
    }

    fn tickets(&mut self) -> Run<Option<u32>> {
        Ok(self.lobby.filter(|_| self.readable))
    }

    fn score(&mut self) -> Run<Option<u32>> {
        let late = self.clock - self.round_start > 3.0;
        Ok(self.at.is_none().then(|| if late { self.scores[0] } else { 0 }))
    }

    fn next_enabled(&mut self) -> Run<bool> {
        self.tick();
        Ok(true)
    }

    fn lacks_tickets(&mut self) -> Run<bool> {
        Ok(self.red)
    }

    fn count(&mut self) -> Run<Option<(u32, u32)>> {
        self.tick();
        Ok(self.readable.then_some((self.picked, self.earned.unwrap_or(0))))
    }

    fn screen(&mut self) -> Run<Option<Screen>> {
        self.tick();
        Ok(self.at)
    }

    fn orders(&mut self) -> Run<(Option<Order>, Option<Order>)> {
        self.tick();
        Ok((self.card(self.made), self.card(self.made + 1)))
    }

    fn choices(&mut self, _: Option<&Order>) -> Run<[Option<Order>; 3]> {
        self.tick();
        Ok([None, self.card(self.made), None])
    }

    fn click(&mut self, pos: Pos, _: f64) -> Run<()> {
        self.clock += 0.12;
        match (pos, self.at) {
            (START_BUTTON, None) if self.lobby.take().is_some() => {
                self.log.push("start");
                self.round_start = self.clock;
            }
            (RESET, None) => {
                self.log.push("reset");
                self.dialog = self.has_dialog;
            }
            (REMAKE_BUTTON, None) if self.dialog => {
                self.log.push("remake");
                (self.dialog, self.step) = (false, Some(1));
            }
            (NEXT_BUTTON, None) => {
                self.log.push("click");
                if self.click_works {
                    self.next();
                }
            }
            (EXIT_BUTTON, Some(Screen::Pause)) => {
                self.log.push("end");
                self.at = Some(Screen::End);
            }
            (REMAKE_BUTTON, Some(Screen::End)) => {
                self.log.push("result");
                self.at = Some(Screen::Result);
            }
            (BLANK, Some(Screen::Result)) => {
                self.log.push("reward");
                self.at = Some(Screen::Reward);
                let earned = self.earned.unwrap_or(boxes_of(Some(self.scores[0])));
                (self.earned, self.picked) = (Some(earned), earned.min(self.tickets));
            }
            (MINUS_BUTTON, Some(Screen::Reward)) => {
                self.log.push("-");
                self.picked -= 1;
            }
            (CLAIM_BUTTON, Some(Screen::Reward)) => {
                self.log.push("claimed");
                if self.claim_works {
                    self.at = Some(Screen::Claimed);
                }
            }
            (RETRY_BUTTON, Some(Screen::Claimed)) => {
                self.log.push("game");
                self.scores.remove(0);
                (self.at, self.step, self.earned, self.round_start) = (None, Some(1), None, self.clock);
            }
            // 재료. 판이 막 끝난 순간에 눌릴 수도 있다
            _ => assert!(Item::ALL.iter().any(|i| button_of(*i) == pos), "엉뚱한 클릭 {pos:?} {:?}", self.at),
        }
        if self.stop_at == Some(pos) {
            self.stop_at = None;
            return Err(Halt::Stopped);
        }
        Ok(())
    }

    fn tap(&mut self, key: Key) -> Run<()> {
        self.clock += 0.035;
        match (key, self.at) {
            (Key::Esc, None) => {
                self.log.push("pause");
                self.at = Some(Screen::Pause);
            }
            (Key::Space, _) => {
                self.log.push("space");
                if self.space_works && self.at.is_none() {
                    self.next();
                }
            }
            other => panic!("엉뚱한 키 {other:?}"),
        }
        Ok(())
    }
}

/// 시작한 상태의 매크로.
fn start(world: Fake, change: impl FnOnce(&mut Data)) -> Macro<Fake> {
    let m = Macro::new(Shared::new(settings(change)), world);
    m.state().toggle();
    m
}

/// (모은 상자, 몇 번째 판, 목표 도달, 오류)
fn sums(m: &Macro<Fake>) -> (u32, u32, bool, bool) {
    let s = m.state();
    (s.banked, s.round, s.reached, s.failed)
}

fn exits(m: &Macro<Fake>) -> Vec<&'static str> {
    m.world.log.iter().copied().filter(|x| *x != "space").collect()
}

#[test]
fn claims_at_the_goal_and_stops() {
    let mut m = start(Fake { scores: vec![25120], ..Fake::new() }, |d| d.tickets = 100);
    assert_eq!(m.play(), Err(Halt::Stopped));
    assert_eq!(exits(&m), ["pause", "end", "result", "reward", "claimed"]);
    let s = m.state();
    assert_eq!((s.running, s.mode(), s.banked, s.progress()), (false, Mode::Reached, 50, Some(1.0)));
    assert_eq!((s.message.0, s.message.1[0].1.as_str()), ("일정표 {n}장 사용, 보상 수령함", "100"));
}

#[test]
fn plays_many_rounds() {
    let mut m = start(Fake { scores: vec![25120, 25300, 10100], ..Fake::new() }, |d| d.tickets = 240);
    assert_eq!(m.state().goal(), Some(25000));
    assert_eq!(m.play(), Err(Halt::Stopped));
    let round = ["pause", "end", "result", "reward", "claimed", "game"];
    assert_eq!(exits(&m), [&round[..], &round[..], &round[..5]].concat());
    let s = m.state();
    assert_eq!((s.round, s.banked, s.reached, s.goal()), (3, 120, true, Some(10000)));
}

#[test]
fn uses_all_tickets_from_the_start_screen() {
    // 설정한 100장이 아니라 남은 130장을 쓴다
    let world = Fake { lobby: Some(130), tickets: 65, scores: vec![25120, 8000], ..Fake::new() };
    let mut m = start(world, |d| (d.use_all, d.target_on) = (true, false));
    assert_eq!(m.play(), Err(Halt::Stopped));
    assert_eq!(exits(&m), ["start", "pause", "end", "result", "reward", "claimed", "game", "pause", "end", "result", "reward", "-", "claimed"]);
    assert_eq!(sums(&m), (65, 2, true, false));
    // 못 읽거나 남은 것이 없으면 시작하지 않는다
    for (lobby, readable, failed) in [(50, false, true), (1, true, false)] {
        let mut m = start(Fake { lobby: Some(lobby), readable, ..Fake::new() }, |d| d.use_all = true);
        assert_eq!(m.play(), Err(Halt::Stopped));
        assert_eq!((exits(&m).len(), m.state().failed, m.world.lobby), (0, failed, Some(lobby)));
    }
}

#[test]
fn never_claims_more_than_set() {
    // 실제 있었던 판: 목표 26개인데 27개를 벌었다.
    let mut m = start(Fake { scores: vec![13314], earned: Some(27), ..Fake::new() }, |d| d.tickets = 52);
    assert_eq!(m.play(), Err(Halt::Stopped));
    assert_eq!(exits(&m), ["pause", "end", "result", "reward", "-", "claimed"]);
    assert_eq!((m.world.picked, sums(&m)), (26, (26, 1, true, false)));
}

#[test]
fn does_not_claim_when_it_should_not() {
    // 일정표가 없을 때, 개수를 못 읽을 때
    for world in [Fake { red: true, ..Fake::new() }, Fake { readable: false, ..Fake::new() }] {
        let mut m = start(Fake { scores: vec![13314], ..world }, |d| d.tickets = 52);
        assert_eq!(m.play(), Err(Halt::Stopped));
        assert_eq!((m.world.at, m.state().mode()), (Some(Screen::Reward), Mode::Failed));
        assert!(!m.world.log.contains(&"claimed"));
    }
    // 수령이 안 눌리면 두 번까지만
    let mut m = start(Fake { scores: vec![25120], claim_works: false, ..Fake::new() }, |_| ());
    assert_eq!(m.play(), Err(Halt::Stopped));
    assert_eq!((m.world.log.iter().filter(|x| **x == "claimed").count(), m.state().failed), (2, true));
}

#[test]
fn stops_when_tickets_run_out() {
    let mut m = start(Fake { scores: vec![25120], tickets: 20, ..Fake::new() }, |d| d.tickets = 240);
    assert_eq!(m.play(), Err(Halt::Stopped));
    let s = m.state();
    assert_eq!((m.world.at, s.banked, s.running, s.failed, s.reached), (Some(Screen::Claimed), 20, false, false, false));
}

#[test]
fn resumes_after_losing_focus() {
    // 다시 도전을 누른 직후 게임 창이 뒤로 갔다 와도 새 판에서 Esc를 누르지 않는다.
    let mut m = start(Fake { scores: vec![25120, 5000], stop_at: Some(RETRY_BUTTON), ..Fake::new() }, |d| d.tickets = 240);
    assert_eq!(m.play(), Err(Halt::Stopped));
    m.leave().unwrap();
    assert_eq!((m.world.at, sums(&m), m.state().leaving), (None, (50, 2, false, false), Leaving::No));
    assert_eq!(m.world.log.iter().filter(|x| **x == "pause").count(), 1);
}

#[test]
fn gives_up_on_unknown_screen() {
    let mut m = start(Fake { step: None, ..Fake::new() }, |_| ());
    m.state().leaving = Leaving::Exit;
    assert_eq!(m.leave(), Err(Halt::Stopped));
    assert_eq!((m.world.log.len(), m.state().mode()), (0, Mode::Failed));
}

#[test]
fn handles_rounds_that_end_by_themselves() {
    let mut m = start(Fake { scores: vec![20100, 5100], ends_after: 6.0, ..Fake::new() }, |d| d.tickets = 100);
    assert_eq!(m.play(), Err(Halt::Stopped));
    assert_eq!(exits(&m), ["reward", "claimed", "game", "pause", "end", "result", "reward", "claimed"]);
    assert_eq!(sums(&m), (50, 2, true, false));
    let mut m = start(Fake { scores: vec![300], ends_after: 6.0, ..Fake::new() }, |d| d.tickets = 100);
    assert_eq!(m.play(), Err(Halt::Stopped));
    assert_eq!(sums(&m), (0, 1, false, true));
}

#[test]
fn without_auto_exit_finishes_the_cup_and_stops() {
    let mut m = start(Fake { scores: vec![1005], ..Fake::new() }, |d| (d.tickets, d.auto_exit) = (4, false));
    assert_eq!(m.play(), Err(Halt::Stopped));
    let s = m.state();
    assert_eq!((exits(&m).len(), m.world.step, s.mode(), s.gate.value, s.leaving), (0, Some(1), Mode::Reached, Some(1005), Leaving::No));
}

#[test]
fn makes_coffee() {
    // 바가 뜨는 잔도 끼어 있다
    let mut m = start(Fake { scores: vec![600], bar_next: true, ..Fake::new() }, |d| d.tickets = 2);
    m.state().target_changed();
    assert_eq!(m.play(), Err(Halt::Stopped));
    assert!(m.world.made >= 1 && m.state().retries == 0, "{:?}", m.world.log);
}

#[test]
fn next_button() {
    let advance = |m: &mut Macro<Fake>, to| m.advance(to, 1.5, &mut |_| Ok(())).unwrap();
    let mut m = start(Fake::new(), |_| ());
    assert!(advance(&mut m, 2) && advance(&mut m, 1));
    assert_eq!(m.world.log, ["space", "space"]);
    // 스페이스가 안 통하면 클릭으로 바꾸고 계속 쓴다
    let mut m = start(Fake { space_works: false, ..Fake::new() }, |_| ());
    assert!(advance(&mut m, 2) && advance(&mut m, 1));
    assert_eq!(m.world.log, ["space", "click", "click"]);
    // 다 안 통하면 원래 방법을 유지한다
    for usual in [false, true] {
        let mut m = start(Fake { space_works: false, click_works: false, ..Fake::new() }, |_| ());
        m.next_by_click = usual;
        assert!(!advance(&mut m, 2));
        assert_eq!((m.world.log.len(), m.next_by_click), (3, usual));
    }
    // 화면 전환 중에는 더 누르지 않는다
    let mut m = start(Fake { step: None, ..Fake::new() }, |_| ());
    assert!(!advance(&mut m, 2));
    assert_eq!(m.world.log.len(), 1);
    // 타이밍 바를 지나간다
    let mut m = start(Fake { step: Some(2), bar_next: true, ..Fake::new() }, |_| ());
    assert!(advance(&mut m, 1));
}

#[test]
fn resets() {
    for (step, has_dialog, log) in [(1, true, vec!["reset", "remake"]), (2, true, vec!["reset", "remake"]), (1, false, vec!["reset"])] {
        let mut m = start(Fake { step: Some(step), has_dialog, ..Fake::new() }, |_| ());
        m.reset().unwrap();
        assert_eq!((m.world.step, &m.world.log), (Some(1), &log));
    }
}

#[test]
fn ingredient_buttons() {
    let want = [
        (Orange, (1568, 290)), (Green, (1869, 290)), (Small, (1568, 525)), (Large, (1869, 525)), (Milk, (1568, 290)), (Ice, (1718, 290)),
        (Water, (1869, 290)), (Vanilla, (1568, 525)), (Caramel, (1869, 525)), (Snowtop, (1568, 760)),
    ];
    for (item, pos) in want {
        assert_eq!(button_of(item), pos, "{item:?}");
    }
}

// ---------------------------------------------------------------- 창과 위젯

/// 화면 없이 창을 그려 본다.
struct Stage {
    ctx: egui::Context,
    shared: Shared,
    window: ui::Window,
    time: f64,
}

impl Stage {
    fn new() -> Self {
        let shared = Shared::new(settings(|_| ()));
        Stage { ctx: ui::test_context(), window: ui::Window::new(shared.clone()), shared, time: 0.0 }
    }

    /// 한 번 그리고 (글자, 자리) 목록을 돌려준다.
    fn frame(&mut self, events: Vec<egui::Event>) -> Vec<(String, egui::Rect)> {
        self.time += 0.1;
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(430.0, 1100.0))),
            time: Some(self.time),
            events,
            ..Default::default()
        };
        let mut out = self.ctx.run_ui(input, |ui| self.window.show(ui));
        out.textures_delta.clear();
        fn texts(shape: &egui::Shape, out: &mut Vec<(String, egui::Rect)>) {
            match shape {
                egui::Shape::Text(t) => out.push((t.galley.text().to_string(), t.visual_bounding_rect())),
                egui::Shape::Vec(list) => list.iter().for_each(|s| texts(s, out)),
                _ => {}
            }
        }
        let mut all = Vec::new();
        out.shapes.iter().for_each(|s| texts(&s.shape, &mut all));
        all
    }

    fn click(&mut self, pos: egui::Pos2) -> Vec<(String, egui::Rect)> {
        let press = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        self.frame(vec![egui::Event::PointerMoved(pos)]);
        self.frame(vec![press(true)]);
        self.frame(vec![press(false)]);
        self.frame(Vec::new())
    }

    fn find(&mut self, text: &str) -> egui::Rect {
        let all = self.frame(Vec::new());
        all.iter().find(|(t, _)| t == text).unwrap_or_else(|| panic!("{text} 없음: {all:?}")).1
    }

    fn data(&self) -> Data {
        self.shared.lock().data().clone()
    }
}

#[test]
fn window_changes_settings() {
    let mut s = Stage::new();
    s.frame(Vec::new());
    let plus = s.find("+").center();
    s.click(plus);
    assert_eq!(s.data().tickets, 102);
    let minus = s.find("−").center();
    s.click(minus);
    s.click(minus);
    assert_eq!(s.data().tickets, 98);
    // 직접 입력
    let field = s.find("98장").center();
    s.click(field);
    s.frame(Vec::new()); // 누르면 숫자 전체가 골라져 바로 새로 쓸 수 있다
    s.frame(vec![egui::Event::Text("59".into())]);
    s.click(egui::pos2(200.0, 1090.0));
    assert_eq!(s.data().tickets, 59);
    // 목표를 바꾸면 예전 "목표 도달"이 남지 않는다
    s.shared.lock().reached = true;
    s.click(plus);
    assert_eq!((s.data().tickets, s.shared.lock().mode()), (60, Mode::Stopped));
    // 스위치는 이름과 같은 줄의 오른쪽 끝에 있다
    let on = s.find("게임 위에 위젯 표시");
    s.click(egui::pos2(380.0, on.center().y));
    assert!(!s.data().widget);
    let on = s.find("목표 사용");
    s.click(egui::pos2(380.0, on.center().y));
    assert!(!s.data().target_on);
    s.click(plus); // 목표를 끄면 눌러도 안 바뀐다
    assert_eq!(s.data().tickets, 60);
    let start = s.find("시작   F8").center();
    s.click(start);
    assert!(s.shared.lock().running);
    s.click(start);
    assert!(!s.shared.lock().running);
}

#[test]
fn restarts_into_the_update_only_when_stopped() {
    let mut s = Stage::new();
    s.frame(Vec::new());
    s.shared.lock().updated = Some("9.9.9".into());
    s.frame(Vec::new());
    let press = s.find("다시 시작").center();
    s.shared.lock().toggle();
    s.click(press); // 매크로가 도는 중에는 눌리지 않는다
    assert!(!s.shared.lock().restart && !s.shared.lock().quit);
    s.shared.lock().toggle();
    s.click(press);
    assert!(s.shared.lock().restart && s.shared.lock().quit);
}

#[test]
fn window_combos() {
    let mut s = Stage::new();
    s.shared.lock().settings.data.key_toggle = 1;
    s.frame(Vec::new());
    let quit = s.find("F9").center();
    let open = s.click(quit);
    let f1 = open.iter().rfind(|(t, _)| t == "F1").unwrap().1.center();
    let after = s.click(f1); // 이미 쓰는 키는 바뀌지 않고 이유를 보여 준다
    assert_eq!(s.data().key_quit, 9);
    assert!(after.iter().any(|(t, _)| t.contains("F1는 이미")));
    let lang = s.find("한국어").center();
    let open = s.click(lang);
    let en = open.iter().find(|(t, _)| t == "English").unwrap().1.center();
    s.click(en);
    assert_eq!(s.data().lang, Lang::En);
}

#[test]
fn english_window_has_no_korean() {
    let mut s = Stage::new();
    for change in [|_: &mut Data| (), |d: &mut Data| d.auto_exit = false, |d: &mut Data| d.target_on = false] {
        {
            let mut state = s.shared.lock();
            state.settings.data.lang = Lang::En;
            change(&mut state.settings.data);
            state.order = Some(vec![Orange, Medium, Ice, Caramel]);
            state.round = 2;
        }
        s.frame(Vec::new());
        // 창 제목은 다른 프로그램의 것이라 뺀다. 고른 창은 GeForce NOW 다.
        let left: Vec<String> =
            s.frame(Vec::new()).into_iter().map(|(t, _)| t).filter(|t| hangul(t) && t != "언어 / Language").collect();
        assert_eq!(left, Vec::<String>::new());
        let view = View::of(&s.shared.lock());
        assert!(shell::menu_texts(&view, true).iter().all(|t| !hangul(t)));
        assert_eq!(view.detail, "Fruity + Medium + Ice + Caramel");
    }
    assert_eq!(tr(Lang::En, "목표"), "Goal");
}

/// 720p 창부터 4K까지, Windows 배율 100~200%. 창이 화면 구석에 있어도 된다.
#[test]
fn widget_stays_out_of_read_areas() {
    let areas =
        [v::CARDS, v::HEADER, v::DIALOG, v::BAR, v::NEXT, v::PAUSE, v::RESULT, v::REWARD, v::CLAIMED, v::COST, v::COUNT, v::PEAK, v::START, v::TICKETS];
    for width in [640, 1280, 1920, 2560, 3840] {
        for dpi in [1.0, 1.25, 1.5, 2.0] {
            for right in [true, false] {
                let (x, y, w, h) = shell::hud_place((300, 200, width, width * 9 / 16), right, dpi);
                let k = f64::from(width) / v::BASE_W;
                let [x, y, w, h] = [x - 300, y - 200, w, h].map(|n| f64::from(n) / k);
                for (ax, ay, aw, ah) in areas.map(|(x, y, w, h)| (x as f64, y as f64, w as f64, h as f64)) {
                    assert!(x >= ax + aw || ax >= x + w || y >= ay + ah || ay >= y + h, "{width} {dpi} {right}");
                }
                assert!(x + w < if right { 1610.0 } else { 875.0 }); // 점수와 타이머를 가리지 않는다
                assert!(!right || x > 1125.0);
            }
        }
    }
}

#[test]
fn draws_widget_and_icon() {
    let shared = Shared::new(settings(|_| ()));
    let mut s = shared.lock();
    (s.order, s.done, s.gate.value) = (Some(vec![Orange, Medium, Ice, Caramel]), 12, Some(13450));
    let mut view = View::of(&s);
    view.clock = "04:12".into();
    let mut images = Vec::new();
    for mode in Mode::ALL {
        (view.mode, view.running, view.title) = (mode, mode == Mode::Running, mode.korean().into());
        let mut canvas = shell::paint_hud(&view, 520, 142).unwrap();
        let px = canvas.pixels();
        assert_eq!((px[3], px[(71 * 520 + 260) * 4 + 3]), (0, 242)); // 모서리는 투명, 가운데는 거의 불투명
        let bright = px.chunks_exact(4).filter(|p| p[1] > 150).count();
        assert!(bright > 500, "글자가 안 보임 {bright}");
        images.extend(px.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]));
    }
    let icon = coffee_rgba(0xb4b0ef, 32);
    assert_eq!((icon[3], &icon[(4 * 32 + 16) * 4..][..4]), (0, &[0xb4, 0xb0, 0xef, 255][..]));
    if let Some(path) = std::env::var_os("SILVERBARISTA_HUD") {
        Img::new(520, 142 * 6, 3, images).save(path.as_ref()).unwrap();
        // 문서 그림 (모서리는 투명)
        let mut canvas = shell::paint_hud(&View::example(Lang::Ko), 520, 142).unwrap();
        let rgba = canvas.pixels().chunks_exact(4).flat_map(|p| {
            let plain = |c: u8| (u32::from(c) * 255 / u32::from(p[3]).max(1)).min(255) as u8;
            [plain(p[2]), plain(p[1]), plain(p[0]), p[3]]
        });
        ::image::RgbaImage::from_vec(520, 142, rgba.collect()).unwrap().save("../docs/images/widget.png").unwrap();
    }
}

/// 속도를 잰다: cargo test --release speed -- --ignored --nocapture
#[test]
#[ignore]
fn speed() {
    let [f, _] = sample(1);
    let cards = cut(&f, v::CARDS);
    let third = load("third_card.png");
    v::warm_up();
    let time = |name: &str, act: &dyn Fn()| {
        act();
        let begin = std::time::Instant::now();
        (0..50).for_each(|_| act());
        println!("{name}: {:.2} ms", begin.elapsed().as_secs_f64() * 1000.0 / 50.0);
    };
    time("카드 두 장", &|| assert!(v::read_order(&cards, 0).is_some() && v::read_order(&cards, 1).is_some()));
    time("세 칸", &|| assert!((0..3).filter(|r| v::read_order(&third, *r).is_some()).count() == 1));
    time("단계", &|| assert!(v::read_step(&cut(&f, v::HEADER)).is_some()));
    time("점수", &|| assert!(v::read_score(&cut(&f, v::SCORE)).is_some()));
    time("타이밍 바", &|| assert!(v::read_bar(&cut(&f, v::BAR)).is_none()));
    let bar = load("bar_a.png");
    time("타이밍 바의 화살표", &|| assert!(v::read_bar(&bar).is_some()));
    // 1440p 화면에서 카드 영역 캡처
    let shot = crate::win::capture((192, 264, 557, 655)).unwrap();
    time("축소만", &|| assert_eq!(resize(&shot, 435, 512).w, 435));
    time("카드 캡처와 축소", &|| assert_eq!(resize(&crate::win::capture((192, 264, 557, 655)).unwrap(), 435, 512).w, 435));
}
