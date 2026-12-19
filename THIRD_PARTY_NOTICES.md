# 타사 구성 요소 안내 / Third-party notices

## 게임 이미지 / Game images

`assets/templates`와 `tests/samples`의 이미지는 SilverPalace 화면에서 잘라낸 조각입니다. 권리는 게임사에 있고 MIT 라이선스가 적용되지 않으며, 화면 인식과 테스트에만 씁니다. 권리자가 요청하면 삭제합니다. [이슈](https://github.com/Mangom72/SilverBarista/issues)로 알려 주십시오.

These images are small crops of the game screen. They belong to the game's rights holders and are not covered by the MIT License. They will be removed at the rights holder's request.

## 구성 요소 / Components

아래는 모두 `SilverBarista.exe`에 들어 있으며, 라이선스 전문도 exe와 이 저장소에 함께 있습니다. / All of these are bundled in `SilverBarista.exe`, together with their license texts.

| 구성 요소 | 라이선스 | 전문 |
| --- | --- | --- |
| [Qt 6 / PySide6 / Shiboken6](https://doc.qt.io/qtforpython-6/) 6.12.1 | LGPL-3.0 | [LGPL](licenses/LGPL-3.0-only.txt), [GPL](licenses/GPL-3.0-only.txt) |
| [OpenCV / opencv-python](https://github.com/opencv/opencv-python) 5.1.0 | Apache-2.0 / MIT | [MIT](licenses/opencv-python.txt), [포함된 구성 요소](licenses/opencv-third-party.txt) |
| [NumPy](https://numpy.org/) 2.5.5 | BSD-3-Clause | [전문](licenses/numpy.txt) |
| [python-mss](https://github.com/BoboTiG/python-mss) 10.2.0 | MIT | [전문](licenses/mss.txt) |
| [Python](https://www.python.org/) 3.12 | PSF-2.0 | [전문](licenses/python.txt) |
| [PyInstaller](https://pyinstaller.org/) 6.22.3 | GPL-2.0 (부트로더 예외) | [전문](licenses/pyinstaller.txt) |
| [Pretendard](https://github.com/orioncactus/pretendard) | OFL-1.1 | [전문](assets/fonts/Pretendard-OFL.txt) |

Qt, PySide6, Shiboken6은 수정하지 않았습니다. 소스는 [Qt 다운로드 페이지](https://download.qt.io/official_releases/)에서 받을 수 있고, 다른 버전의 Qt로 바꾸려면 README의 **개발** 항목대로 이 저장소에서 exe를 다시 만드십시오.

Qt, PySide6 and Shiboken6 are unmodified. Their source is available from the [Qt download page](https://download.qt.io/official_releases/). To use a different Qt version, rebuild the exe from this repository as described in the README.
