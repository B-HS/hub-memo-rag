#!/bin/sh
set -eu

hub_url=${1:-}
case "$hub_url" in
    https://?*) ;;
    *)
        echo '쓰는 법: deploy/mac/install.sh https://<hub 의 주소>' >&2
        exit 1
        ;;
esac

here=$(cd "$(dirname "$0")" && pwd)
agents="$HOME/Library/LaunchAgents"
domain="gui/$(id -u)"

if ! embeddings=$(command -v text-embeddings-router); then
    echo '임베딩 서버가 없습니다. 먼저 실행하세요: brew install text-embeddings-inference' >&2
    exit 1
fi
if [ ! -s "$HOME/.config/hub-memo-rag/hub_token" ]; then
    echo '토큰이 없습니다. 먼저 터미널에서 실행하세요: deploy/mac/token.sh' >&2
    exit 1
fi

cargo install --path "$here/../.." --root "$HOME/.cargo" --locked
mkdir -p "$agents" "$HOME/Library/Logs"

for name in net.gumyo.hub-memo-embeddings net.gumyo.hub-memo-rag; do
    sed -e "s|HOME_DIRECTORY|$HOME|g" -e "s|HUB_ADDRESS|$hub_url|g" -e "s|EMBEDDINGS_PROGRAM|$embeddings|g" \
        "$here/$name.plist" > "$agents/$name.plist"
    launchctl bootout "$domain/$name" 2> /dev/null || true
    while launchctl print "$domain/$name" > /dev/null 2>&1; do
        sleep 1
    done
    launchctl bootstrap "$domain" "$agents/$name.plist"
    echo "켰습니다: $name"
done
