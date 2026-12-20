#!/bin/sh
# Git Bash용: GNU 도구 체인에 필요한 MinGW를 PATH에 넣고 cargo를 실행한다.
# 빌드한 exe에 이 PC의 폴더 이름이 들어가지 않게 경로도 바꿔 넣는다.
cd "$(dirname "$0")" || exit 1
home=$(cygpath -w "$HOME")
export RUSTFLAGS="--remap-path-prefix=$home=~"
PATH="${MINGW:-$HOME/dev/winlibs/mingw64/bin}:$HOME/.cargo/bin:$PATH" exec cargo "$@"
