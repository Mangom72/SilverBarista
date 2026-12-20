//! 파이썬 버전(OpenCV)이 같은 화면에서 낸 답과 비교한다.
//! 정답(local/parity)은 개인 화면에서 뽑아 저장소에 없으므로, 있을 때만 돈다.
use std::collections::BTreeMap;

use crate::image::{Img, Scene, resize};
use crate::vision::{self as v, Item, Screen, Slot};

const NAMES: [&str; 13] =
    ["orange", "blue", "green", "small", "medium", "large", "milk", "ice", "water", "vanilla", "hazelnut", "caramel", "snowtop"];

fn name(item: Item) -> &'static str {
    NAMES[item as usize]
}

fn or_dash<T: ToString>(x: Option<T>) -> String {
    x.map_or("-".into(), |x| x.to_string())
}

#[test]
fn same_as_python() {
    let Ok(index) = std::fs::read_to_string("../local/parity/index.tsv") else {
        eprintln!("local/parity 없음: 건너뜀");
        return;
    };
    let data = std::fs::read("../local/parity/data.bin").unwrap();
    let mut tally: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let mut wrong = Vec::new();
    let mut shrunk: Option<Img> = None;
    let mut worst = 0.0f64;
    for (line, row) in index.lines().enumerate() {
        let f: Vec<&str> = row.split('\t').collect();
        let n = |i: usize| f[i].parse::<usize>().unwrap();
        let (kind, want) = (f[0], f[5]);
        let img = Img::new(n(1), n(2), n(3), data[n(4)..n(4) + n(1) * n(2) * n(3)].to_vec());
        let flag = |b: bool| u8::from(b).to_string();
        let got = match kind.split_once(':') {
            Some(("screen", s)) => {
                let at = ["pause", "end", "result", "reward", "claimed"].iter().position(|x| *x == s).unwrap();
                flag(v::is_screen(Screen::ALL[at], &img))
            }
            Some(("match", s)) => {
                let at = NAMES.iter().position(|x| *x == s).unwrap();
                let (score, x, y) = Scene::new(&img).find(v::icon_template(Item::ALL[at]));
                let w: Vec<f64> = want.split(',').map(|x| x.parse().unwrap()).collect();
                worst = worst.max((score - w[0]).abs());
                if (score - w[0]).abs() < 0.002 && (x as f64, y as f64) == (w[1], w[2]) { want.into() } else { format!("{score:.6},{x},{y}") }
            }
            _ => match kind {
                "order0" | "order1" | "order2" => v::read_order(&img, kind[5..].parse().unwrap())
                    .map_or("-".into(), |o| o.iter().map(|i| name(*i)).collect::<Vec<_>>().join(",")),
                "slot" => match v::read_slot(&img) {
                    Slot::Item(i) => name(i).into(),
                    Slot::Empty => "-".into(),
                    Slot::Unsure => "?".into(),
                },
                "step" => or_dash(v::read_step(&img)),
                "dialog" => flag(v::is_remake_dialog(&img)),
                "lacks" => flag(v::lacks_tickets(&img)),
                "next" => flag(v::next_enabled(&img)),
                "score" => or_dash(v::read_score(&img)),
                "count" => or_dash(v::read_count(&img).map(|(a, b)| format!("{a},{b}"))),
                "bar" => or_dash(v::read_bar(&img).map(|b| format!("{},{},{}", b.arrow.map_or("x".into(), |a| a.to_string()), b.top, b.bottom))),
                "resize" => {
                    let (w, h) = want.split_once(',').unwrap();
                    shrunk = Some(resize(&img, w.parse().unwrap(), h.parse().unwrap()));
                    continue;
                }
                "resized" => {
                    let mine = shrunk.take().unwrap();
                    let off = mine.data.iter().zip(&img.data).map(|(a, b)| a.abs_diff(*b)).max().unwrap();
                    if off <= 1 { String::new() } else { format!("최대 차이 {off}") }
                }
                other => panic!("{other}"),
            },
        };
        let entry = tally.entry(kind.into()).or_default();
        entry.0 += 1;
        if got != want {
            entry.1 += 1;
            wrong.push(format!("{}줄 {kind}: 파이썬 {want} / 러스트 {got}", line + 1));
        }
    }
    for (kind, (all, bad)) in &tally {
        println!("{kind:16} {all:4}개 중 다름 {bad}");
    }
    println!("점수 최대 차이 {worst:.6}");
    for w in wrong.iter().take(30) {
        println!("{w}");
    }
    assert!(wrong.is_empty(), "{}건이 다름", wrong.len());
}
