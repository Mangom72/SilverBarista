# 타사 구성 요소 안내 / Third-party notices

## 게임 이미지 / Game images

`assets/templates`와 `tests/samples`의 이미지는 SilverPalace 화면에서 잘라낸 조각입니다. 권리는 게임사에 있고 MIT 라이선스가 적용되지 않으며, 화면 인식과 테스트에만 씁니다. 권리자가 요청하면 삭제합니다. [이슈](https://github.com/Mangom72/SilverBarista/issues)로 알려 주십시오.

These images are small crops of the game screen. They belong to the game's rights holders and are not covered by the MIT License. They will be removed at the rights holder's request.

## 구성 요소 / Components

아래는 `SilverBarista.exe` 2.x에 들어 있으며, 라이선스 전문도 exe(**고급 → 라이선스**)와 이 저장소에 함께 있습니다. / These are bundled in `SilverBarista.exe` 2.x, together with their license texts (**Advanced → Licenses**).

| 구성 요소 | 라이선스 | 전문 |
| --- | --- | --- |
| [egui / eframe](https://github.com/emilk/egui), [winit](https://github.com/rust-windowing/winit), [glutin](https://github.com/rust-windowing/glutin) 등 Rust 패키지 / and other Rust crates | MIT, Apache-2.0, BSD, ISC, Zlib, Unicode-3.0 등 | [전문](licenses/rust-crates.txt) |
| [Rust 표준 라이브러리 / Rust standard library](https://github.com/rust-lang/rust) | MIT 또는 Apache-2.0 | [안내](https://github.com/rust-lang/rust/blob/master/COPYRIGHT) |
| [Pretendard](https://github.com/orioncactus/pretendard) | OFL-1.1 | [전문](assets/fonts/Pretendard-OFL.txt) |

MinGW로 만든 exe에는 [mingw-w64](https://www.mingw-w64.org/) 런타임과 GCC 런타임(GCC Runtime Library Exception)도 들어갑니다. / Builds made with MinGW also contain the mingw-w64 runtime and the GCC runtime (GCC Runtime Library Exception).

1.x(Python) 버전의 구성 요소 안내는 [v1.1.0의 안내](https://github.com/Mangom72/SilverBarista/blob/v1.1.0/THIRD_PARTY_NOTICES.md)에 있습니다. / For 1.x (Python), see the [notices of v1.1.0](https://github.com/Mangom72/SilverBarista/blob/v1.1.0/THIRD_PARTY_NOTICES.md).
