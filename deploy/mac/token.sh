#!/bin/sh
set -eu

directory="$HOME/.config/hub-memo-rag"
service="gui/$(id -u)/net.gumyo.hub-memo-rag"

if [ ! -t 0 ]; then
    echo '터미널에서 직접 실행하고 토큰을 붙여 넣으세요.' >&2
    exit 1
fi

trap 'stty echo' EXIT
trap 'exit 1' INT TERM
printf '토큰(권한 all:memo:index, 화면에 보이지 않음): '
stty -echo
IFS= read -r token
stty echo
echo

case "$token" in
    hub_?*) ;;
    *)
        echo 'hub_ 로 시작하는 토큰이 아닙니다. 아무것도 바꾸지 않았습니다.' >&2
        exit 1
        ;;
esac

umask 077
mkdir -p "$directory"
printf '%s\n' "$token" > "$directory/hub_token.new"
mv "$directory/hub_token.new" "$directory/hub_token"
echo "저장했습니다: $directory/hub_token"

if launchctl print "$service" > /dev/null 2>&1; then
    launchctl kickstart -k "$service"
    echo 'RAG 서버를 다시 켰습니다.'
fi
