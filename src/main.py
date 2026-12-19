"""실행 시작점."""
import ctypes
import logging
import threading

import app
import lang
from macro import Macro
from settings import Settings


def main():
    app.DATA.mkdir(parents=True, exist_ok=True)
    logging.basicConfig(filename=app.LOG, filemode="w", encoding="utf-8", level=logging.INFO,
                        format="%(asctime)s.%(msecs)03d %(message)s", datefmt="%H:%M:%S")
    settings = Settings()
    lang.use(settings["lang"])
    # 두 번 켜면 입력이 겹친다.
    kernel32 = ctypes.WinDLL("kernel32", use_last_error=True)
    kernel32.CreateMutexW(None, False, app.NAME)
    if ctypes.get_last_error() == 183:
        ctypes.windll.user32.MessageBoxW(None, lang.tr("이미 실행 중입니다. 작업표시줄 트레이의 커피잔을 누르세요."),
                           app.NAME, 0x40)
        return
    macro = Macro(settings)
    worker = threading.Thread(target=macro.run)
    try:
        import ui
        window = ui.App(macro)
        worker.start()
        window.exec()
    except Exception:
        logging.exception("화면 오류")
        raise
    finally:
        macro.request_quit()


if __name__ == "__main__":
    main()
