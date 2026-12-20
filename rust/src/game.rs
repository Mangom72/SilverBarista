//! 게임 조작: 진행 순서, 영업 종료와 수령. 고른 게임 창이 앞에 있을 때만 입력한다.

use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use crate::image::{Img, resize};
use crate::lang::{Values, fill};
use crate::logic::{BarAim, Chooser, Peek, ScoreGate, Why};
use crate::settings::{BOX_MAX, BOX_POINTS, BOX_TICKETS, Data, Settings, boxes_of};
use crate::vision::{self as v, Bar, Item, Order, Region, Screen, name_of};
use crate::win::{self, Key, Rect};
use crate::{app, log};

// ---- 조절값 (초) ----
const MOVE_DELAY: f64 = 0.035; // 커서 이동 후 누르기 전
const HOLD: f64 = 0.035; // 버튼/키를 누르고 있는 시간
const CLICK_GAP: f64 = 0.05; // 클릭 사이
const MAX_SLOW: f64 = 3.0; // 실패할 때마다 느려지는 배율의 상한
const SNAP_AFTER: f64 = 0.8; // 이 시간 넘게 못 읽으면 카드 영역을 debug/ 에 저장
const SNAP_MAX: u32 = 10;
const SCORE_EVERY: f64 = 0.1; // 점수를 읽는 간격
pub const BAR_LAG: f64 = 0.07; // 타이밍 바: 화면 지연 + 입력 지연. 늦게 눌리면 늘리고 빠르면 줄인다
const BAR_COOLDOWN: f64 = 0.35; // 한 번 누른 뒤 다음 판정까지
const STEP_TIMEOUTS: [f64; 3] = [0.45, 0.6, 1.0]; // 다음을 누른 뒤 화면 전환 대기 (시도별)
const EXIT_TIMEOUT: f64 = 60.0; // 영업 종료부터 다음 판 시작까지

pub type Pos = (i32, i32);
pub const RESET: Pos = (361, 1006);
pub const NEXT_BUTTON: Pos = (1717, 1030);
pub const REMAKE_BUTTON: Pos = (1178, 667); // 확인창의 "다시 제조"
pub const EXIT_BUTTON: Pos = (200, 1026); // 일시 정지 메뉴의 "영업 종료"
pub const BLANK: Pos = (1000, 880); // 결과 화면의 빈 곳
pub const CLAIM_BUTTON: Pos = (1352, 1029); // 보상 화면의 "보상 수령"
pub const MINUS_BUTTON: Pos = (828, 547); // 보상 화면에서 받을 상자 줄이기
pub const RETRY_BUTTON: Pos = (1264, 1029); // 수령한 뒤의 "다시 도전"

pub const START_BUTTON: Pos = (1712, 979); // 영업 전 화면의 "제조 시작"

/// 재료 버튼. 원두와 토핑은 세 개씩 같은 자리에 있다.
pub fn button_of(item: Item) -> Pos {
    match item {
        Item::Snowtop => (1568, 760),
        _ => ([1568, 1718, 1869][item as usize % 3], [290, 525][item as usize / 3 % 2]),
    }
}

/// 하던 일을 멈추는 이유.
#[derive(Debug, PartialEq)]
pub enum Halt {
    /// 정지했거나 게임 창이 뒤로 갔다.
    Stopped,
    /// 목표 점수에 닿았다. 만들던 커피를 버리고 영업을 종료한다.
    Reached,
    /// 캡처나 입력이 안 된다.
    Broken(String),
}

impl From<String> for Halt {
    fn from(why: String) -> Self {
        Halt::Broken(why)
    }
}

pub type Run<T> = Result<T, Halt>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Running,
    Dry,
    Waiting,
    Stopped,
    Reached,
    Failed,
}

impl Mode {
    pub const ALL: [Mode; 6] = [Mode::Running, Mode::Dry, Mode::Waiting, Mode::Stopped, Mode::Reached, Mode::Failed];

    pub fn korean(self) -> &'static str {
        ["실행 중", "인식만", "창 대기", "정지", "목표 도달", "오류"][self as usize]
    }
}

/// 영업 종료의 어디까지 했는지.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leaving {
    No,
    Exit,
    Claim,
    Retry,
}

/// 화면과 조작이 함께 보는 상태.
pub struct State {
    pub settings: Settings,
    pub running: bool,
    pub quit: bool,
    /// 시작할 때마다 바뀐다. 정지하고 바로 다시 시작해도 하던 일을 이어서 하지 않게 한다.
    run: u32,
    pub gate: ScoreGate,
    pub reached: bool,
    /// 앞선 판에서 모은 상자
    pub banked: u32,
    /// 몇 번째 판
    pub round: u32,
    pub leaving: Leaving,
    /// 이번 판을 빼고 앞서 받은 상자
    before: u32,
    /// 일정표가 모자라 번 상자를 다 못 고름
    short: bool,
    /// 끝낸 판의 목표 점수
    last_goal: Option<Option<u32>>,
    /// 시작 화면에서 읽은 남은 일정표. 있으면 설정한 장수 대신 이만큼 모두 쓴다
    pub all: Option<u32>,
    elapsed: f64,
    since: Option<Instant>,
    pub order: Option<Order>,
    pub done: u32,
    pub retries: u32,
    /// (한국어 문구, 값). 화면에서 앱 언어로 바꾼다
    pub message: (&'static str, Values),
    pub failed: bool,
    pub finished: bool,
    /// 받아 둔 새 버전
    pub updated: Option<String>,
    /// 끝낸 뒤 새 버전을 켤지
    pub restart: bool,
}

impl State {
    pub fn new(settings: Settings) -> Self {
        State {
            settings,
            running: false,
            quit: false,
            run: 0,
            gate: ScoreGate::default(),
            reached: false,
            banked: 0,
            round: 1,
            leaving: Leaving::No,
            before: 0,
            short: false,
            last_goal: None,
            all: None,
            elapsed: 0.0,
            since: None,
            order: None,
            done: 0,
            retries: 0,
            message: ("", Vec::new()),
            failed: false,
            finished: false,
            updated: None,
            restart: false,
        }
    }

    pub fn data(&self) -> &Data {
        &self.settings.data
    }

    /// 화면과 기록에 남긴다. 기록은 항상 한국어다.
    pub fn say(&mut self, text: &'static str, values: Values) {
        log!("{}", if text.is_empty() { "정지".into() } else { fill(text, &values) });
        self.message = (text, values);
    }

    /// 대기 이유. 매 프레임 불리므로 바뀔 때만 기록한다.
    fn idle(&mut self, text: &'static str, values: Values) {
        if (self.message.0, &self.message.1) != (text, &values) {
            self.say(text, values);
        }
    }

    pub fn mode(&self) -> Mode {
        if self.failed {
            Mode::Failed
        } else if self.reached {
            Mode::Reached
        } else if !self.running {
            Mode::Stopped
        } else if win::game_rect(&self.data().window).is_none() {
            Mode::Waiting
        } else if self.data().dry {
            Mode::Dry
        } else {
            Mode::Running
        }
    }

    /// 목표까지 채울 상자 수.
    pub fn boxes(&self) -> u32 {
        self.all.map_or(self.data().boxes(), |n| n / BOX_TICKETS)
    }

    fn target_on(&self) -> bool {
        self.all.is_some() || self.data().target_on
    }

    /// 목표에 닿으면 스스로 종료하고 수령하는지.
    fn auto_exit(&self) -> bool {
        self.all.is_some() || (self.data().target_on && self.data().auto_exit)
    }

    /// 이번 판에서 채울 점수. 목표를 껐으면 None.
    pub fn goal(&self) -> Option<u32> {
        if !self.target_on() {
            return None;
        }
        if let Some(goal) = self.last_goal {
            return goal;
        }
        Some(self.boxes().saturating_sub(self.banked).clamp(1, BOX_MAX) * BOX_POINTS)
    }

    /// 전체 목표 중 채운 비율. 목표를 껐거나 점수를 아직 모르면 None.
    pub fn progress(&self) -> Option<f32> {
        let score = self.gate.value.filter(|_| self.target_on())?;
        let now = if self.last_goal.is_some() { 0 } else { score.min(BOX_MAX * BOX_POINTS) };
        Some((((self.banked * BOX_POINTS + now) as f32) / ((self.boxes() * BOX_POINTS) as f32)).min(1.0))
    }

    /// 멈춘 뒤 목표를 바꾸면 예전 "목표 도달" 표시를 지운다.
    pub fn target_changed(&mut self) {
        if self.reached {
            (self.reached, self.last_goal, self.banked, self.message) = (false, None, 0, ("", Vec::new()));
            self.all = None;
        }
    }

    /// 이번에 시작한 뒤 흐른 시간(초).
    pub fn clock(&self) -> f64 {
        self.since.map_or(self.elapsed, |since| since.elapsed().as_secs_f64())
    }

    pub fn toggle(&mut self) {
        if self.running {
            self.stop("", Vec::new());
            return;
        }
        (self.failed, self.reached, self.gate) = (false, false, ScoreGate::default());
        (self.done, self.retries, self.banked) = (0, 0, 0);
        (self.round, self.leaving, self.last_goal, self.all) = (1, Leaving::No, None, None);
        self.since = Some(Instant::now());
        self.say("시작", Vec::new());
        self.run = self.run.wrapping_add(1);
        self.running = true;
    }

    fn stop(&mut self, why: &'static str, values: Values) {
        (self.running, self.elapsed) = (false, self.clock());
        self.since = None;
        self.say(why, values);
    }

    pub fn request_quit(&mut self) {
        (self.running, self.quit) = (false, true);
    }
}

#[derive(Clone)]
pub struct Shared(Arc<Mutex<State>>);

impl Shared {
    pub fn new(settings: Settings) -> Self {
        Shared(Arc::new(Mutex::new(State::new(settings))))
    }

    pub fn lock(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(|p| p.into_inner())
    }
}

/// 단축키를 지켜본다. 별도 스레드에서 돈다.
pub fn watch_keys(shared: &Shared) {
    let mut down: [Option<bool>; 13] = [None; 13];
    loop {
        let (toggle, quit) = {
            let s = shared.lock();
            if s.quit {
                return;
            }
            (s.data().key_toggle, s.data().key_quit)
        };
        for (key, quits) in [(toggle, false), (quit, true)] {
            if key == 0 {
                continue;
            }
            let now = win::f_key_down(key);
            // 처음 보는 키는 이미 눌려 있어도 동작시키지 않는다 (막 설정을 바꿨을 수 있다)
            if now && down[key as usize] == Some(false) {
                let mut s = shared.lock();
                if quits { s.request_quit() } else { s.toggle() }
            }
            down[key as usize] = Some(now);
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// 게임을 보고 만지는 방법. 테스트에서는 가짜 게임으로 바꾼다.
pub trait World {
    fn now(&self) -> f64;
    /// 정지하면 Stopped.
    fn sleep(&mut self, sec: f64) -> Run<()>;
    /// 정지하거나 게임 창이 뒤로 가면 Stopped.
    fn grab(&mut self, region: Region) -> Run<Img>;
    /// slow 는 실패가 잦을 때 늘리는 대기 배율.
    fn click(&mut self, pos: Pos, slow: f64) -> Run<()>;
    fn tap(&mut self, key: Key) -> Run<()>;

    fn step(&mut self) -> Run<Option<u8>> {
        Ok(v::read_step(&self.grab(v::HEADER)?))
    }

    fn bar(&mut self) -> Run<Option<Bar>> {
        Ok(v::read_bar(&self.grab(v::BAR)?))
    }

    fn dialog(&mut self) -> Run<bool> {
        Ok(v::is_remake_dialog(&self.grab(v::DIALOG)?))
    }

    fn score(&mut self) -> Run<Option<u32>> {
        Ok(v::read_score(&self.grab(v::SCORE)?))
    }

    fn next_enabled(&mut self) -> Run<bool> {
        Ok(v::next_enabled(&self.grab(v::NEXT)?))
    }

    fn lacks_tickets(&mut self) -> Run<bool> {
        Ok(v::lacks_tickets(&self.grab(v::COST)?))
    }

    fn count(&mut self) -> Run<Option<(u32, u32)>> {
        Ok(v::read_count(&self.grab(v::COUNT)?))
    }

    /// 영업을 시작하기 전 화면인지.
    fn lobby(&mut self) -> Run<bool> {
        Ok(v::is_lobby(&self.grab(v::PEAK)?, &self.grab(v::START)?))
    }

    /// 그 화면의 남은 일정표.
    fn tickets(&mut self) -> Run<Option<u32>> {
        Ok(v::read_tickets(&self.grab(v::TICKETS)?))
    }

    /// 영업을 끝낼 때 지나는 화면.
    fn screen(&mut self) -> Run<Option<Screen>> {
        for screen in Screen::ALL {
            if v::is_screen(screen, &self.grab(screen.region())?) {
                return Ok(Some(screen));
            }
        }
        Ok(None)
    }

    fn orders(&mut self) -> Run<(Option<Order>, Option<Order>)> {
        let cards = self.grab(v::CARDS)?;
        Ok((v::read_order(&cards, 0), v::read_order(&cards, 1)))
    }

    /// 세 칸의 주문. 3번은 앞의 두 칸에 다음 주문이 없을 때만 읽는다.
    fn choices(&mut self, made: Option<&Order>) -> Run<[Option<Order>; 3]> {
        let cards = self.grab(v::CARDS)?;
        let (first, second) = (v::read_order(&cards, 0), v::read_order(&cards, 1));
        let look = made.is_some() && first.is_none() && (second.is_none() || second.as_ref() == made);
        let third = if look { v::read_order(&cards, 2) } else { None };
        Ok([first, second, third])
    }
}

/// 진짜 화면과 입력.
pub struct Desktop {
    shared: Shared,
    begin: Instant,
    run: u32,
    rect: Rect,
}

impl Desktop {
    pub fn new(shared: Shared) -> Self {
        Desktop { shared, begin: Instant::now(), run: 0, rect: (0, 0, 0, 0) }
    }

    /// 아직 돌고 있으면 게임 창의 실행 파일 이름.
    fn alive(&self) -> Run<String> {
        let s = self.shared.lock();
        if s.quit || !s.running || s.run != self.run { Err(Halt::Stopped) } else { Ok(s.data().window.clone()) }
    }

    fn check(&mut self) -> Run<()> {
        self.rect = win::game_rect(&self.alive()?).ok_or(Halt::Stopped)?;
        Ok(())
    }

    /// 누른 채로 HOLD 만큼 있다가, 도중에 멈추더라도 반드시 뗀다.
    fn press(&mut self, act: impl Fn(bool) -> Result<(), String>) -> Run<()> {
        act(true)?;
        let held = self.sleep(HOLD);
        act(false)?;
        held
    }
}

impl World for Desktop {
    fn now(&self) -> f64 {
        self.begin.elapsed().as_secs_f64()
    }

    fn sleep(&mut self, sec: f64) -> Run<()> {
        let end = self.now() + sec;
        loop {
            let left = end - self.now();
            if left <= 0.0 {
                return Ok(());
            }
            self.alive()?;
            std::thread::sleep(Duration::from_secs_f64(left.min(0.02)));
        }
    }

    fn grab(&mut self, (x, y, w, h): Region) -> Run<Img> {
        self.check()?;
        let (x0, y0, rw, rh) = self.rect;
        let (sx, sy) = (f64::from(rw) / v::BASE_W, f64::from(rh) / v::BASE_H);
        let at = |start: i32, n: usize, k: f64| (f64::from(start) + n as f64 * k).round() as i32;
        let shot = win::capture((at(x0, x, sx), at(y0, y, sy), at(0, w, sx), at(0, h, sy)))?;
        Ok(resize(&shot, w, h))
    }

    fn click(&mut self, (x, y): Pos, slow: f64) -> Run<()> {
        self.check()?;
        let (x0, y0, w, h) = self.rect;
        win::move_to(
            f64::from(x0) + f64::from(x) * f64::from(w) / v::BASE_W,
            f64::from(y0) + f64::from(y) * f64::from(h) / v::BASE_H,
        )?;
        self.sleep(MOVE_DELAY * slow)?;
        self.check()?;
        self.press(win::button)?;
        self.sleep(CLICK_GAP * slow)
    }

    fn tap(&mut self, key: Key) -> Run<()> {
        self.check()?;
        self.press(|down| win::key(key, down))
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Arrival {
    No,
    Yes,
    Bar,
}

/// 타이밍 바를 어떻게 읽었는지. 안 눌렸을 때 이유를 기록으로 알 수 있게 한다.
#[derive(Default)]
struct Reads {
    all: u32,
    lost: u32,
    low: usize,
    high: usize,
    presses: u32,
}

impl Reads {
    fn add(&mut self, arrow: Option<usize>) {
        self.all += 1;
        match arrow {
            Some(a) if self.high == 0 => (self.low, self.high) = (a, a),
            Some(a) => (self.low, self.high) = (self.low.min(a), self.high.max(a)),
            None => self.lost += 1,
        }
    }
}

pub struct Macro<W> {
    shared: Shared,
    pub world: W,
    slow: f64,
    snaps: u32,
    /// 다음을 스페이스 대신 클릭으로 누를지
    pub next_by_click: bool,
    scored: f64,
}

/// 기다리는 동안 틈틈이 하는 일.
type Each<'a, W> = &'a mut dyn FnMut(&mut Macro<W>) -> Run<()>;

impl Macro<Desktop> {
    /// 화면과 별도 스레드에서 돈다.
    pub fn run(&mut self) {
        loop {
            let (running, run, dry) = {
                let s = self.shared.lock();
                if s.quit {
                    break;
                }
                (s.running, s.run, s.data().dry)
            };
            if running {
                (self.slow, self.world.run) = (1.0, run);
                let done = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| if dry { self.watch() } else { self.play() }));
                let error = match done {
                    Ok(Err(Halt::Broken(why))) => Some(why),
                    Err(_) => Some("panic".into()),
                    _ => None,
                };
                let mut s = self.shared.lock();
                s.order = None;
                if let Some(error) = error {
                    s.failed = true;
                    s.stop("{error} (실행 기록을 확인하세요)", vec![("error", error)]);
                }
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        self.shared.lock().finished = true;
    }
}

impl<W: World> Macro<W> {
    pub fn new(shared: Shared, world: W) -> Self {
        Macro { shared, world, slow: 1.0, snaps: 0, next_by_click: false, scored: f64::NEG_INFINITY }
    }

    pub fn state(&self) -> MutexGuard<'_, State> {
        self.shared.lock()
    }

    fn say(&self, text: &'static str, values: Values) {
        self.state().say(text, values);
    }

    fn idle(&self, text: &'static str, values: Values) {
        self.state().idle(text, values);
    }

    fn click(&mut self, pos: Pos) -> Run<()> {
        self.world.click(pos, self.slow)
    }

    fn wait(&mut self, timeout: f64, cond: &mut dyn FnMut(&mut Self) -> Run<bool>, each: Each<W>) -> Run<bool> {
        let end = self.world.now() + timeout;
        loop {
            if cond(self)? {
                return Ok(true);
            }
            if self.world.now() > end {
                return Ok(false);
            }
            each(self)?;
            self.world.sleep(0.01)?;
        }
    }

    fn wait_step(&mut self, step: u8, timeout: f64) -> Run<bool> {
        self.wait(timeout, &mut |m| Ok(m.world.step()? == Some(step)), &mut |_| Ok(()))
    }

    // ---- 점수 ----
    /// 점수를 읽는다. 완료 직후에는 빛 효과에 가려서, 만드는 동안 틈틈이 부른다.
    pub fn track_score(&mut self) -> Run<()> {
        let now = self.world.now();
        if now - self.scored < SCORE_EVERY {
            return Ok(());
        }
        self.scored = now;
        let read = self.world.score()?;
        let mut s = self.state();
        let goal = s.goal();
        s.gate.push(read, goal, now);
        if s.gate.hit && s.auto_exit() && !s.data().dry { Err(Halt::Reached) } else { Ok(()) }
    }

    /// 자동 종료를 껐을 때: 목표에 닿았으면 만들던 커피까지 끝내고 Step 1에서 멈춘다.
    pub fn check_target(&mut self) -> Run<()> {
        self.track_score()?;
        if !self.state().gate.hit {
            return Ok(());
        }
        self.bank();
        let mut s = self.state();
        (s.reached, s.leaving) = (true, Leaving::No);
        s.stop("목표에 도달해 멈춤", Vec::new());
        Err(Halt::Stopped)
    }

    // ---- 영업 종료와 다시 도전 ----
    /// 이번 판의 상자를 더하고 영업 종료 단계로 들어간다.
    fn bank(&mut self) -> u32 {
        let mut s = self.state();
        let got = boxes_of(s.gate.value);
        s.last_goal = Some(s.goal());
        (s.before, s.short) = (s.banked, false);
        s.banked += got;
        s.leaving = Leaving::Exit;
        let score = s.gate.value.map_or("-".into(), |x| x.to_string());
        log!("    {}판째: 점수 {score}, 상자 {got}개 (합계 {} / {})", s.round, s.banked, s.boxes());
        got
    }

    /// Esc, 영업 종료, 확인, 결과를 지나 보상을 수령한다. 목표를 채웠으면 멈추고 아니면 다시 도전한다.
    /// 아는 화면이 보일 때만 누르고, 도중에 게임 창이 뒤로 갔다 와도 leaving 으로 이어서 한다.
    pub fn leave(&mut self) -> Run<()> {
        self.state().order = None;
        self.idle("영업 종료 중", Vec::new());
        let (mut claims, end) = (0, self.world.now() + EXIT_TIMEOUT);
        while self.world.now() < end {
            let now = self.world.screen()?;
            let leaving = self.state().leaving;
            match now {
                Some(Screen::Pause) => self.click(EXIT_BUTTON)?,
                Some(Screen::End) => self.click(REMAKE_BUTTON)?,
                Some(Screen::Result) => self.click(BLANK)?,
                Some(Screen::Reward) => {
                    if leaving == Leaving::Exit {
                        self.snap_reward()?;
                    }
                    if self.world.lacks_tickets()? {
                        return self.give_up("일정표가 모자라 수령하지 않고 멈춤");
                    }
                    if claims == 2 {
                        return self.give_up("보상 수령이 안 됨");
                    }
                    self.fit_count()?;
                    claims += 1;
                    self.state().leaving = Leaving::Claim;
                    self.idle("보상 수령", Vec::new());
                    self.click(CLAIM_BUTTON)?;
                }
                Some(Screen::Claimed) => {
                    let mut s = self.state();
                    let (used, all) = (s.banked * BOX_TICKETS, s.boxes());
                    let n = ("n", used.to_string());
                    if s.short || s.banked >= all {
                        (s.leaving, s.reached) = (Leaving::No, !s.short);
                        let why = if s.short { "일정표가 모자라 {n}장만 쓰고 멈춤" } else { "일정표 {n}장 사용, 보상 수령함" };
                        s.stop(why, vec![n]);
                        return Err(Halt::Stopped);
                    }
                    s.leaving = Leaving::Retry;
                    s.idle("다시 도전 (일정표 {n} / {all}장)", vec![n, ("all", (all * BOX_TICKETS).to_string())]);
                    drop(s);
                    self.click(RETRY_BUTTON)?;
                }
                None => {
                    if self.world.step()?.is_none() {
                        if leaving == Leaving::Exit && self.world.bar()?.is_some() {
                            self.play_bar()?; // 타이밍 바가 떠 있으면 끝내고 나간다
                        }
                        self.world.sleep(0.05)?; // 화면 전환이나 카운트다운
                        continue;
                    }
                    match leaving {
                        Leaving::Retry => {
                            // 새 판이 열렸다
                            let mut s = self.state();
                            (s.leaving, s.last_goal, s.gate) = (Leaving::No, None, ScoreGate::default());
                            s.round += 1;
                            let n = s.round.to_string();
                            s.say("{n}판째 시작", vec![("n", n)]);
                            return Ok(());
                        }
                        Leaving::Exit => self.world.tap(Key::Esc)?,
                        _ => {
                            self.world.sleep(0.05)?;
                            continue;
                        }
                    }
                }
            }
            self.wait(2.0, &mut |m| Ok(m.world.screen()? != now), &mut |_| Ok(()))?;
        }
        self.give_up("영업 종료나 다시 도전이 안 됨")
    }

    /// 목표보다 많이 벌었으면 -를 눌러, 설정한 일정표보다 더 쓰지 않게 한다.
    fn fit_count(&mut self) -> Run<()> {
        let want = {
            let s = self.state();
            s.boxes().saturating_sub(s.before).max(1)
        };
        let mut pressed = 0;
        for _ in 0..15 {
            let (picked, earned) = match self.world.count()? {
                Some((picked, earned)) if picked <= want || pressed < 3 => (picked, earned),
                _ => {
                    self.world.sleep(0.1)?;
                    continue;
                }
            };
            if picked <= want {
                let mut s = self.state();
                (s.banked, s.short) = (s.before + picked, picked < earned.min(want));
                log!("    상자 {picked}/{earned}개 수령 (목표까지 {want}개)");
                return Ok(());
            }
            pressed += 1;
            for _ in want..picked {
                self.click(MINUS_BUTTON)?;
            }
            self.world.sleep(0.2)?;
        }
        if boxes_of(self.state().gate.value) + 2 < want {
            return Ok(()); // 못 읽어도 목표를 넘길 수 없는 판
        }
        self.give_up("상자 개수를 못 맞춰 수령하지 않고 멈춤")
    }

    fn give_up(&mut self, why: &'static str) -> Run<()> {
        let mut s = self.state();
        (s.failed, s.leaving) = (true, Leaving::No);
        s.stop(why, Vec::new());
        Err(Halt::Stopped)
    }

    /// 보상 화면 가운데를 저장한다 (상자 수가 맞는지 확인용).
    fn snap_reward(&mut self) -> Run<()> {
        self.world.sleep(0.5)?;
        let round = self.state().round;
        let img = self.world.grab((600, 400, 800, 440))?;
        app::save_debug(&format!("reward_{round:02}.png"), &img);
        Ok(())
    }

    /// 못 읽은 주문 카드 영역만 저장한다 (원인 확인용).
    fn snap(&mut self) -> Run<()> {
        if self.snaps >= SNAP_MAX {
            return Ok(());
        }
        self.snaps += 1;
        let cards = self.world.grab(v::CARDS)?;
        app::save_debug(&format!("unread_{:02}.png", self.snaps), &cards);
        let [a, b] = [0, 1].map(|row| name_of(v::read_order(&cards, row).as_deref()));
        log!("    판독 지연, debug/unread_{:02}.png 저장 (1번: {a} | 2번: {b})", self.snaps);
        Ok(())
    }

    // ---- 단계 이동 ----
    fn press_next(&mut self) -> Run<()> {
        if self.next_by_click { self.click(NEXT_BUTTON) } else { self.world.tap(Key::Space) }
    }

    /// 화살표가 금색 구간에 올 때마다 스페이스. 바가 사라지면 끝 (보통 두 번).
    fn play_bar(&mut self) -> Run<()> {
        self.say("타이밍 바", Vec::new());
        let begin = self.world.now();
        let mut reads = Reads::default();
        let done = self.aim_bar(begin, &mut reads);
        let Reads { all, lost, low, high, presses } = reads;
        let sec = self.world.now() - begin;
        let every = sec * 1000.0 / f64::from(all.max(1));
        log!("    바 {sec:.1}초: {all}번 읽음 (평균 {every:.0}ms), 화살표 못 찾음 {lost}번, 움직임 {low}~{high}, {presses}번 누름");
        done
    }

    fn aim_bar(&mut self, begin: f64, reads: &mut Reads) -> Run<()> {
        let mut aim = BarAim::new(BAR_LAG);
        let mut seen = begin;
        let mut pressed = f64::NEG_INFINITY;
        let mut trace: Vec<String> = Vec::new();
        loop {
            let before = self.world.now();
            let state = self.world.bar()?;
            let now = (before + self.world.now()) / 2.0;
            let cooling = now - pressed < BAR_COOLDOWN;
            if let Some(Bar { arrow, top, bottom }) = state {
                seen = now;
                reads.add(arrow);
                if cooling {
                    let arrow = arrow.map_or("-".into(), |a| a.to_string());
                    trace.push(format!("{:.0}ms:{arrow}", (now - pressed) * 1000.0));
                } else if let Some(arrow) = arrow
                    && let Some(wait) = aim.push(now, arrow as f64, top as f64, bottom as f64)
                {
                    // 읽는 데 걸린 시간만큼은 이미 지났다
                    let left = now + wait - self.world.now();
                    self.world.sleep(left.max(0.0))?;
                    pressed = self.world.now();
                    self.world.tap(Key::Space)?;
                    reads.presses += 1;
                    log!("    바 {}번째 누름: 화살표 {arrow}, 금색 {top}~{bottom}, {}, {:.0}ms 뒤", reads.presses, aim.info, wait * 1000.0);
                    aim.clear();
                }
            } else if now - seen > 0.4 {
                break;
            }
            if !trace.is_empty() && !cooling {
                log!("    누른 뒤 화살표 {}", trace.join(" ")); // BAR_LAG 조정용
                trace.clear();
            }
            if now - begin > 15.0 {
                self.say("타이밍 바 시간 초과", Vec::new());
                return Ok(());
            }
            self.world.sleep(0.001)?;
        }
        self.say("타이밍 바 끝 ({n}번 누름)", vec![("n", reads.presses.to_string())]);
        Ok(())
    }

    fn arrived(&mut self, target: u8) -> Run<Arrival> {
        if self.world.step()? == Some(target) {
            return Ok(Arrival::Yes);
        }
        Ok(if target == 1 && self.world.bar()?.is_some() { Arrival::Bar } else { Arrival::No })
    }

    /// 다음을 눌러 target 단계로 간다. 씹히면 스페이스와 클릭을 번갈아 쓰고,
    /// 통한 방법을 계속 쓴다. 중간에 타이밍 바가 뜨면 처리한다.
    pub fn advance(&mut self, target: u8, slow: f64, each: Each<W>) -> Run<bool> {
        let (begin, usual) = (self.world.now(), self.next_by_click);
        let (mut got, mut tries) = (Arrival::No, 0);
        let mut check = |m: &mut Self| {
            got = m.arrived(target)?;
            Ok(got != Arrival::No)
        };
        for timeout in STEP_TIMEOUTS {
            tries += 1;
            self.press_next()?;
            if self.wait(timeout, &mut check, each)? {
                break;
            }
            // 전환 중이면 더 누르지 않는다
            if self.world.step()? != Some(3 - target) {
                self.wait(slow, &mut check, each)?;
                break;
            }
            self.next_by_click = !self.next_by_click;
        }
        let mut ok = got == Arrival::Yes;
        if got == Arrival::Bar {
            self.play_bar()?;
            ok = self.wait(4.0, &mut |m| Ok(m.world.step()? == Some(target)), &mut Self::track_score)?;
        }
        let how = if self.next_by_click { "클릭" } else { "스페이스" };
        let took = self.world.now() - begin;
        log!("    Step {target}까지 {took:.2}초 ({how}, {tries}번째){}", if ok { "" } else { " 실패" });
        if !ok {
            self.next_by_click = usual; // 통한 방법이 없으면 원래대로
            self.say("Step {n}로 넘어가지 않음", vec![("n", target.to_string())]);
        }
        Ok(ok)
    }

    /// "다시 제조" 확인창을 누르고 Step 1로 돌아올 때까지 기다린다.
    fn confirm_remake(&mut self) -> Run<bool> {
        for _ in 0..2 {
            self.click(REMAKE_BUTTON)?;
            if self.wait_step(1, 1.0)? {
                return Ok(true);
            }
            if !self.world.dialog()? {
                break;
            }
        }
        self.wait_step(1, 1.0)
    }

    pub fn reset(&mut self) -> Run<()> {
        self.say("초기화", Vec::new());
        self.click(RESET)?;
        let ok = if self.wait(0.8, &mut |m| m.world.dialog(), &mut |_| Ok(()))? {
            self.confirm_remake()?
        } else {
            // 고른 게 없으면 확인창이 안 뜰 수 있다
            match self.world.step()? {
                Some(1) => true,
                Some(2) => self.advance(1, 1.5, &mut |_| Ok(()))?,
                _ => false,
            }
        };
        if !ok {
            self.say("초기화 실패", Vec::new());
        }
        Ok(())
    }

    // ---- 진행 ----
    /// 만드는 동안 다음 주문과 점수를 본다.
    fn look(&mut self, peek: &mut Peek) -> Run<()> {
        let (first, second) = self.world.orders()?;
        peek.push(first, second);
        self.track_score()
    }

    /// 한 잔 만들기. (제출 여부, 미리 읽은 다음 주문)
    fn make(&mut self, order: &[Item]) -> Run<(bool, Option<Order>)> {
        let mut peek = Peek::new(order);
        for item in order.iter().filter(|i| !i.topping()) {
            self.click(button_of(*item))?;
        }
        if !self.wait(0.8, &mut |m| m.world.next_enabled(), &mut |_| Ok(()))? {
            self.say("재료 선택이 안 됨", Vec::new());
            self.reset()?;
            return Ok((false, None));
        }
        if !self.advance(2, 1.5, &mut |m| m.look(&mut peek))? {
            return Ok((false, None));
        }
        for item in order.iter().filter(|i| i.topping()) {
            self.click(button_of(*item))?;
        }
        self.look(&mut peek)?;
        if peek.order.is_none() {
            self.look(&mut peek)?;
        }
        let slow = if order.contains(&Item::Snowtop) { 4.0 } else { 1.5 };
        Ok((self.advance(1, slow, &mut |_| Ok(()))?, peek.order))
    }

    pub fn play(&mut self) -> Run<()> {
        if self.state().leaving != Leaving::No {
            self.leave()?; // 영업 종료 도중에 게임 창이 뒤로 갔다 왔다
        }
        loop {
            match self.brew() {
                Err(Halt::Reached) => {
                    self.say("목표 도달, 만들던 커피 중단", Vec::new());
                    self.bank();
                    self.leave()?;
                }
                other => return other,
            }
        }
    }

    /// "제조 시작" 화면에서 켰으면 남은 일정표를 읽어 목표로 삼고 영업을 시작한다.
    /// 켠 뒤 아무것도 하지 않았을 때만 한다 (하다가 나온 사람의 일정표를 쓰지 않게).
    fn open_shop(&mut self) -> Run<bool> {
        let fresh = {
            let s = self.state();
            s.data().use_all && s.all.is_none() && s.gate.value.is_none() && s.done == 0 && s.banked == 0 && s.round == 1
        };
        if !fresh || !self.world.lobby()? {
            return Ok(false);
        }
        self.say("남은 일정표 확인", Vec::new());
        let mut last = None;
        let sure = self.wait(
            5.0,
            &mut |m| {
                let now = m.world.tickets()?;
                let same = now.is_some() && now == last;
                last = now;
                if !same {
                    m.world.sleep(0.2)?;
                }
                Ok(same)
            },
            &mut |_| Ok(()),
        )?;
        let Some(n) = last.filter(|_| sure) else {
            let img = self.world.grab(v::TICKETS)?;
            app::save_debug("tickets.png", &img);
            self.give_up("남은 일정표를 못 읽어 시작하지 않음")?;
            return Ok(false);
        };
        if n < BOX_TICKETS {
            self.state().stop("남은 일정표가 없어 시작하지 않음", Vec::new());
            return Err(Halt::Stopped);
        }
        {
            let mut s = self.state();
            s.all = Some(n);
            s.say("남은 일정표 {n}장을 모두 씁니다", vec![("n", n.to_string())]);
        }
        for _ in 0..3 {
            self.click(START_BUTTON)?;
            if self.wait(3.0, &mut |m| Ok(!m.world.lobby()?), &mut |_| Ok(()))? {
                return Ok(true);
            }
        }
        self.give_up("제조 시작이 안 눌림")?;
        Ok(false)
    }

    /// 목표를 채우기 전에 시간이 다 되어 끝난 판인지.
    fn round_over(&mut self) -> Run<bool> {
        let chained = {
            let s = self.state();
            s.auto_exit() && s.gate.value.is_some()
        };
        Ok(chained && matches!(self.world.screen()?, Some(Screen::Result | Screen::Reward)))
    }

    fn brew(&mut self) -> Run<()> {
        let (mut made, mut cached): (Option<Order>, Option<Order>) = (None, None);
        // 중간부터 시작하면 무엇을 골랐는지 모르므로 비운다
        if self.world.step()? == Some(2) {
            self.reset()?;
        }
        loop {
            if !self.wait_step(1, 1.0)? {
                (made, cached) = (None, None); // 시작 전이거나 끝난 화면
                self.state().order = None;
                if self.world.bar()?.is_some() {
                    self.play_bar()?;
                } else if self.world.dialog()? {
                    self.say("확인창 처리", Vec::new());
                    self.confirm_remake()?;
                } else if self.open_shop()? {
                    continue;
                } else if self.round_over()? {
                    if self.bank() == 0 {
                        return self.give_up("상자를 하나도 못 채워 멈춤");
                    }
                    self.leave()?;
                } else {
                    self.idle("게임 화면 대기", Vec::new());
                }
                continue;
            }
            self.check_target()?;
            let (begin, mut snapped) = (self.world.now(), false);
            let (mut chooser, mut picked) = (Chooser::new(made.clone(), cached.take()), None);
            while picked.is_none() && self.world.now() < begin + 3.0 {
                let seen = self.world.choices(made.as_ref())?;
                picked = chooser.push(seen, self.world.now());
                self.track_score()?;
                if picked.is_none() && !snapped && self.world.now() - begin > SNAP_AFTER {
                    snapped = true;
                    self.snap()?;
                }
            }
            let Some((order, why)) = picked else {
                made = None;
                self.idle("주문 판독 대기", Vec::new());
                continue;
            };
            log!("    주문 고르기 {:.2}초", self.world.now() - begin);
            if why == Why::Retry {
                self.slow = (self.slow * 1.4).min(MAX_SLOW);
            }
            {
                let mut s = self.state();
                if why == Why::Retry {
                    s.retries += 1;
                } else if made.is_some() {
                    s.done += 1;
                }
                s.order = Some(order.clone());
                s.say(why.korean(), Vec::new());
                let score = s.gate.value.map_or("-".into(), |x| x.to_string());
                log!("  {} (지연 x{:.2}, 점수 {score})", name_of(Some(&order)), self.slow);
            }
            let (ok, next) = self.make(&order)?;
            (made, cached) = (ok.then_some(order), next);
        }
    }

    /// 입력 없이 읽기만 한다.
    fn watch(&mut self) -> Run<()> {
        let mut last = None;
        loop {
            let begin = self.world.now();
            let (a, b) = self.world.orders()?;
            self.track_score()?;
            let state = (self.world.step()?, self.world.next_enabled()?, a, b);
            let ms = (self.world.now() - begin) * 1000.0;
            if last.as_ref() != Some(&state) {
                let (step, next, a, b) = &state;
                self.state().order = a.clone();
                self.say(
                    "Step {step} · 다음 버튼 {next} · {ms}ms",
                    vec![
                        ("step", step.map_or("-".into(), |s| s.to_string())),
                        ("next", if *next { "O" } else { "X" }.into()),
                        ("ms", format!("{ms:.0}")),
                    ],
                );
                log!("  1번: {} | 2번: {}", name_of(a.as_deref()), name_of(b.as_deref()));
                last = Some(state);
            }
            self.world.sleep(0.03)?;
        }
    }
}
