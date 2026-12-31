#!/bin/sh
set -eu

log="$HOME/Library/Logs/hub-memo-rag.log"

if ! answer=$(curl -fsS -m 60 http://127.0.0.1:28080/v1/embeddings \
    -H 'content-type: application/json' \
    -d '{"model":"nlpai-lab/KURE-v1","input":["메모를 찾는다"]}'); then
    echo '임베딩 서버가 아직 답하지 않습니다. 모델을 받는 중일 수 있습니다.' >&2
    tail -n 5 "$HOME/Library/Logs/hub-memo-embeddings.log" >&2
    exit 1
fi
count=$(printf '%s' "$answer" | tr -cd ',' | wc -c | tr -d ' ')
if [ "$count" -lt 1023 ]; then
    echo '임베딩 서버가 1,024차원보다 짧은 벡터를 냅니다. 모델을 확인하세요.' >&2
    exit 1
fi
echo '임베딩 서버: 벡터를 냅니다.'

if ! launchctl print "gui/$(id -u)/net.gumyo.hub-memo-rag" 2> /dev/null | grep -q 'state = running'; then
    echo 'RAG 서버가 돌고 있지 않습니다. 기록의 끝:' >&2
    tail -n 5 "$log" >&2
    exit 1
fi
echo 'RAG 서버: 돌고 있습니다. 기록의 끝:'
tail -n 5 "$log"
