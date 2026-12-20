//! 앱 언어. 코드에는 한국어를 쓰고 화면에 보일 때 tr() 로 바꾼다.
//! 게임 화면 인식과는 상관없다.

use windows_sys::Win32::Globalization::GetUserDefaultUILanguage;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    Ko,
    En,
}

impl Lang {
    pub const ALL: [Lang; 2] = [Lang::Ko, Lang::En];

    pub fn code(self) -> &'static str {
        ["ko", "en"][self as usize]
    }

    pub fn name(self) -> &'static str {
        ["한국어", "English"][self as usize]
    }

    /// Windows 표시 언어가 한국어면 한국어, 아니면 영어.
    pub fn system() -> Lang {
        if unsafe { GetUserDefaultUILanguage() } & 0x3FF == 0x12 { Lang::Ko } else { Lang::En }
    }
}

pub type Values = Vec<(&'static str, String)>;

/// {이름} 자리에 값을 넣는다.
pub fn fill(text: &str, values: &[(&'static str, String)]) -> String {
    values.iter().fold(text.to_string(), |t, (name, value)| t.replace(&format!("{{{name}}}"), value))
}

pub fn tr(lang: Lang, text: &'static str) -> &'static str {
    match lang {
        Lang::Ko => text,
        Lang::En => EN.iter().find(|(ko, _)| *ko == text).map_or(text, |(_, en)| en),
    }
}

/// 값을 넣어 번역한다: trf!(lang, "완료 {n}", n = 3)
#[macro_export]
macro_rules! trf {
    ($lang:expr, $text:expr $(, $name:ident = $value:expr)* $(,)?) => {
        $crate::lang::fill($crate::lang::tr($lang, $text), &[$((stringify!($name), $value.to_string())),*])
    };
}

pub const EN: &[(&str, &str)] = &[
    ("실행 중", "Running"),
    ("인식만", "Read only"),
    ("창 대기", "Waiting"),
    ("정지", "Stopped"),
    ("목표 도달", "Goal reached"),
    ("오류", "Error"),
    ("{state} · {n}판째", "{state} · #{n}"),
    ("게임 화면을 클릭하면 이어서 진행합니다", "Click the game window to continue"),
    ("{key}를 누르면 시작합니다", "Press {key} to start"),
    ("완료 {n}", "Done {n}"),
    ("재시도 {n}", "Retry {n}"),
    ("과일향", "Fruity"),
    ("와인향", "Winey"),
    ("우디향", "Woody"),
    ("스몰", "Small"),
    ("미디엄", "Medium"),
    ("라지", "Large"),
    ("우유", "Milk"),
    ("얼음", "Ice"),
    ("뜨거운 물", "Hot water"),
    ("바닐라", "Vanilla"),
    ("헤이즐넛", "Hazelnut"),
    ("캐러멜", "Caramel"),
    ("스노우탑", "Snow top"),
    ("게임 UI 언어를 한국어로 설정하세요. 다른 언어는 인식하지 못합니다.", "Set the game's UI language to Korean. Other languages are not recognized."),
    ("시작 메뉴와 Windows 검색", "Start menu and Windows Search"),
    ("추가", "Add"),
    ("제거", "Remove"),
    ("시작 메뉴를 바꾸지 못했습니다.", "Could not change the Start menu."),
    ("창 닫기 (트레이에서 계속 실행)", "Close (keeps running in the tray)"),
    ("창 닫기", "Close window"),
    ("목표", "Goal"),
    ("목표 사용", "Use a goal"),
    ("사용할 일정표", "Tickets to use"),
    ("사용할 일정표 수", "Number of tickets to use"),
    ("장", ""),
    ("일정표 줄이기", "Fewer tickets"),
    ("일정표 늘리기", "More tickets"),
    ("자동으로 영업 종료하고 수령", "End the round and claim automatically"),
    ("목표 없이 계속 만듭니다.", "Keeps brewing without a goal."),
    ("일정표 {n}장", "Tickets {n}"),
    ("일정표 {n}장 ({left}장 남음)", "Tickets {n} ({left} left over)"),
    ("상자 {n}개", "Boxes {n}"),
    ("{n}판", "{n} rounds"),
    ("{n}점", "{n} pts"),
    ("보상 {n}", "Reward {n}"),
    ("점", "pts"),
    ("목표를 채우면 수령 후 멈추고, 못 채운 채 판이 끝나면 수령 후 다시 도전합니다.", "Claims and stops at the goal. If a round ends early, claims and retries."),
    ("한 판에서 채우면 멈춥니다. 종료와 수령은 직접 하세요.", "Stops when reached within one round. End and claim it yourself."),
    ("시작 화면에서 남은 일정표 모두 쓰기", "Use all tickets from the start screen"),
    ("'제조 시작' 화면에서 {key}를 누르면 남은 일정표를 읽어 모두 씁니다.", "Press {key} on the start screen to read your remaining tickets and use them all."),
    ("게임 창", "Game window"),
    ("매크로를 쓸 창", "Window"),
    ("이 창이 앞에 있을 때만 입력합니다. 게임 화면이 16:9여야 합니다.", "Input is sent only while this window is in front. Needs 16:9."),
    ("위젯", "Widget"),
    ("게임 위에 위젯 표시", "Show widget over the game"),
    ("위치", "Position"),
    ("점수 왼쪽", "Left of score"),
    ("화면 왼쪽 위", "Top left"),
    ("단축키", "Hotkeys"),
    ("시작 / 정지", "Start / Stop"),
    ("프로그램 종료", "Quit"),
    ("없음", "None"),
    ("고급", "Advanced"),
    ("인식만 하기 (입력 안 함)", "Read only (no input)"),
    ("자동 업데이트", "Automatic updates"),
    ("지금 버전 {v}. 새 버전이 있으면 GitHub에서 받아 둡니다.", "Version {v}. New versions are downloaded from GitHub."),
    ("새 버전 {v}을 받았습니다", "Version {v} is ready"),
    ("다시 시작", "Restart"),
    ("실행 기록", "Log"),
    ("라이선스", "Licenses"),
    ("실행 기록 열기", "Open log"),
    ("열기", "Open"),
    ("자동으로 저장됩니다", "Saved automatically"),
    ("시작", "Start"),
    ("쓸 수 없는 값입니다.", "That value can't be used."),
    ("{key}는 이미 다른 동작에 쓰고 있습니다.", "{key} is already in use."),
    ("설정을 저장하지 못했습니다.", "Couldn't save settings."),
    ("창 열기", "Open window"),
    ("상태: {state}", "Status: {state}"),
    ("위젯 숨기기", "Hide widget"),
    ("위젯 표시", "Show widget"),
    ("이미 실행 중입니다. 작업표시줄 트레이의 커피잔을 누르세요.", "Already running. Click the coffee cup in the taskbar tray."),
    ("목표에 도달해 멈춤", "Stopped at the goal"),
    ("영업 종료 중", "Ending the round"),
    ("보상 수령", "Claiming the reward"),
    ("일정표가 모자라 수령하지 않고 멈춤", "Stopped without claiming: not enough tickets"),
    ("보상 수령이 안 됨", "Couldn't claim the reward"),
    ("일정표가 모자라 {n}장만 쓰고 멈춤", "Stopped: out of tickets after using {n}"),
    ("일정표 {n}장 사용, 보상 수령함", "Claimed with {n} tickets"),
    ("다시 도전 (일정표 {n} / {all}장)", "Retrying (tickets {n} / {all})"),
    ("{n}판째 시작", "Round {n} started"),
    ("영업 종료나 다시 도전이 안 됨", "Couldn't end or retry the round"),
    ("상자 개수를 못 맞춰 수령하지 않고 멈춤", "Stopped without claiming: couldn't set the box count"),
    ("남은 일정표 확인", "Checking your tickets"),
    ("남은 일정표를 못 읽어 시작하지 않음", "Not started: couldn't read your tickets"),
    ("남은 일정표가 없어 시작하지 않음", "Not started: no tickets left"),
    ("남은 일정표 {n}장을 모두 씁니다", "Using all {n} tickets"),
    ("제조 시작이 안 눌림", "Couldn't press the start button"),
    ("타이밍 바", "Timing bar"),
    ("타이밍 바 시간 초과", "Timing bar timed out"),
    ("타이밍 바 끝 ({n}번 누름)", "Timing bar done ({n} presses)"),
    ("Step {n}로 넘어가지 않음", "Didn't move to step {n}"),
    ("초기화", "Resetting"),
    ("초기화 실패", "Reset failed"),
    ("재료 선택이 안 됨", "Couldn't pick ingredients"),
    ("목표 도달, 만들던 커피 중단", "Goal reached, dropping this coffee"),
    ("확인창 처리", "Handling a dialog"),
    ("상자를 하나도 못 채워 멈춤", "Stopped: no boxes earned"),
    ("게임 화면 대기", "Waiting for the game screen"),
    ("주문 판독 대기", "Waiting to read an order"),
    ("Step {step} · 다음 버튼 {next} · {ms}ms", "Step {step} · Next {next} · {ms}ms"),
    ("{error} (실행 기록을 확인하세요)", "{error} (check the log)"),
    ("1번 카드", "Card 1"),
    ("2번 카드", "Card 2"),
    ("3번 카드", "Card 3"),
    ("미리 읽은 2번", "Card 2 (read ahead)"),
    ("1번 카드 재시도", "Card 1 retry"),
];
