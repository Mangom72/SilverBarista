//! 다음에 만들 주문을 고르는 규칙 (화면/입력과 분리해 테스트 가능하게 둔다).

use crate::vision::{Item, Order};

/// 타이밍 바: 보이는 화면은 이미 늦었으므로 lag 초 뒤의 위치를 예측해 누를 때를 정한다.
pub struct BarAim {
    lag: f64,
    samples: Vec<[f64; 3]>, // 시각, 화살표, 금색 중심
    last: Option<f64>,
    pub info: String,
}

const BAR_WINDOW: f64 = 0.075;
const BAR_REACH: f64 = 0.25; // 화면을 드문드문 읽을 때는 이 안의 세 번으로 맞춘다

impl BarAim {
    pub fn new(lag: f64) -> Self {
        BarAim { lag, samples: Vec::new(), last: None, info: String::new() }
    }

    pub fn clear(&mut self) {
        *self = BarAim::new(self.lag);
    }

    /// 누를 때가 되었으면 몇 초 뒤에 누를지. 다음 화면을 읽기 전에 지나갈 것 같으면 미리 알려 준다.
    pub fn push(&mut self, now: f64, arrow: f64, top: f64, bottom: f64) -> Option<f64> {
        let (center, half) = ((top + bottom) / 2.0, (bottom - top) / 2.0);
        if self.samples.last().is_some_and(|s| s[1..] == [arrow, center]) {
            return None; // 같은 영상 프레임을 다시 읽은 것
        }
        let step = self.samples.last().map_or(0.0, |s| now - s[0]);
        self.samples.push([now, arrow, center]);
        let third = self.samples.len().saturating_sub(3);
        let mut i = 0;
        self.samples.retain(|s| {
            i += 1;
            now - s[0] <= if i > third { BAR_REACH } else { BAR_WINDOW }
        });
        if self.samples.len() < 3 {
            return None;
        }
        let (a, va, err) = fit(&self.samples, now, 1);
        let (c, vc, _) = fit(&self.samples, now, 2);
        let speed = va - vc;
        if speed.abs() < 20.0 || err > (va.abs() * 0.02).max(8.0) {
            self.last = None; // 멈췄거나 방향을 바꾸는 중
            return None;
        }
        let ahead = (a - c) + speed * self.lag; // 실제로 눌릴 때 금색 중심과의 거리
        let crossed = self.last.is_some_and(|last| last * ahead < 0.0);
        self.last = Some(ahead);
        self.info = format!("속도 {va:.0}, 예상 오차 {ahead:.0}/{half:.0}");
        let wait = -ahead / speed; // 금색 중심에서 눌리기까지 남은 시간
        if (0.0..=step.min(0.1)).contains(&wait) {
            return Some(wait);
        }
        (ahead.abs() <= half * 0.35 || (crossed && ahead.abs() <= half * 0.8)).then_some(0.0)
    }
}

/// 직선 맞춤. (지금 값, 기울기, 최대 오차)
fn fit(samples: &[[f64; 3]], now: f64, k: usize) -> (f64, f64, f64) {
    let n = samples.len() as f64;
    let mt = samples.iter().map(|s| s[0] - now).sum::<f64>() / n;
    let my = samples.iter().map(|s| s[k]).sum::<f64>() / n;
    let slope = samples.iter().map(|s| (s[0] - now - mt) * (s[k] - my)).sum::<f64>()
        / samples.iter().map(|s| (s[0] - now - mt).powi(2)).sum::<f64>();
    let at0 = my - slope * mt;
    (at0, slope, samples.iter().map(|s| (at0 + slope * (s[0] - now) - s[k]).abs()).fold(0.0, f64::max))
}

/// 점수를 따라가며 목표에 닿았는지 본다. 잠깐 잘못 읽은 값은 믿지 않는다.
#[derive(Default)]
pub struct ScoreGate {
    pub value: Option<u32>,
    pub hit: bool,
    armed: bool,
    far: Option<Seen>,
    over: Option<Seen>,
}

#[derive(Clone, Copy)]
struct Seen {
    value: u32,
    first: f64,
    count: u32,
}

const JUMP: u32 = 3000; // 한 잔으로 오를 수 있는 폭보다 넉넉한 값

/// 크게 다른 값과 목표 도달은 세 번, 0.25초 이상 이어져야 인정한다.
fn lasting(seen: &mut Option<Seen>, value: u32, now: f64) -> bool {
    let s = match *seen {
        Some(s) if s.value == value => Seen { count: s.count + 1, ..s },
        _ => Seen { value, first: now, count: 1 },
    };
    *seen = Some(s);
    s.count >= 3 && now - s.first >= 0.25
}

impl ScoreGate {
    /// 이번에 읽은 점수를 넣는다. 멈춰야 하면 hit 가 true가 된다. 목표가 없으면 target은 None.
    pub fn push(&mut self, read: Option<u32>, target: Option<u32>, now: f64) {
        let Some(read) = read else { return };
        let near = self.value.is_some_and(|v| (v..=v + JUMP).contains(&read));
        if !near && !lasting(&mut self.far, read, now) {
            return;
        }
        (self.value, self.far) = (Some(read), None);
        if target.is_none_or(|t| read < t) {
            (self.over, self.hit, self.armed) = (None, false, true);
            return;
        }
        // 이미 목표를 넘긴 판에서 다시 시작했다면 계속하려는 것이므로 멈추지 않는다.
        let sure = lasting(&mut self.over, 0, now);
        self.hit = self.armed && sure;
    }
}

/// 같은 값이 두 번 이어져야 인정한다 (카드 등장/이동 애니메이션 대비).
#[derive(Default)]
struct Stable(Option<Option<Order>>);

impl Stable {
    fn push(&mut self, value: Option<&Order>) -> bool {
        let same = self.0.as_ref().is_some_and(|v| v.as_ref() == value);
        if !same {
            self.0 = Some(value.cloned());
        }
        same
    }
}

/// 첫 카드를 만드는 동안 두 번째 카드를 미리 읽어 둔다.
pub struct Peek {
    current: Order,
    stable: Stable,
    pub order: Option<Order>,
}

impl Peek {
    pub fn new(current: &[Item]) -> Self {
        Peek { current: current.to_vec(), stable: Stable::default(), order: None }
    }

    /// 첫 카드가 지금 만드는 주문일 때만 두 번째 카드가 '다음 주문'이다.
    /// (완료 연출 중에는 지금 만드는 주문이 아직 두 번째 칸에 있다)
    pub fn push(&mut self, first: Option<Order>, second: Option<Order>) {
        if first.as_ref() == Some(&self.current) && second.is_some() && self.stable.push(second.as_ref()) {
            self.order = second;
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    First,
    Second,
    Third,
    Cached,
    Retry,
}

impl Why {
    #[cfg(test)]
    pub const ALL: [Why; 5] = [Why::First, Why::Second, Why::Third, Why::Cached, Why::Retry];

    pub fn korean(self) -> &'static str {
        ["1번 카드", "2번 카드", "3번 카드", "미리 읽은 2번", "1번 카드 재시도"][self as usize]
    }
}

/// Step 1 화면이 열린 뒤 매 프레임 push 하면 (주문, 이유)를 돌려준다.
pub struct Chooser {
    made: Option<Order>,
    cached: Option<Order>,
    stable: Stable,
    start: Option<f64>,
}

const GRACE: f64 = 0.6;

impl Chooser {
    pub fn new(made: Option<Order>, cached: Option<Order>) -> Self {
        Chooser { made, cached, stable: Stable::default(), start: None }
    }

    pub fn push(&mut self, [first, second, third]: [Option<Order>; 3], now: f64) -> Option<(Order, Why)> {
        let start = *self.start.get_or_insert(now);
        let retry = first.is_some();
        // 고른 결과만 안정되면 된다. 다른 카드의 판독이 흔들려도 기다리지 않는다.
        let (order, mut why) = if first.is_some() {
            (first, Why::First)
        } else if self.cached.is_some() {
            (self.cached.clone(), Why::Cached)
        } else if third.is_some() && (second.is_none() || second == self.made) {
            // 연달아 빨리 끝내면 완료된 카드 두 장이 아직 남아 있고 다음 주문은 3번 칸에 뜬다
            (third, Why::Third)
        } else {
            (second, Why::Second)
        };
        if !self.stable.push(order.as_ref()) {
            return None;
        }
        // 방금 만든 주문이 그대로면 완료 반영이 늦은 것일 수 있어 잠시 기다린다.
        if order.is_some() && order == self.made && order != self.cached && why != Why::Third {
            if now - start < GRACE {
                return None;
            }
            if retry {
                why = Why::Retry;
            }
        }
        order.map(|o| (o, why))
    }
}
