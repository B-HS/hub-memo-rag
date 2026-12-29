# 설치

준비할 것은 세 가지다.

1. hub 의 관리자 화면에서 만든 토큰(권한 `all:memo:index`). hub 에 이 권한이 생긴 뒤에 만들 수 있다.
2. 같은 컴퓨터에서 도는 임베딩 서버
3. 이 서버

모델은 `nlpai-lab/KURE-v1`(5.7억, MIT)로 시작한다. 한국어 검색으로 더 학습한 bge-m3 다.

## 설정

| 이름 | 뜻 | 없으면 |
| --- | --- | --- |
| `HUB_URL` | hub 의 주소. `https://` 여야 한다 | 켜지지 않는다 |
| `HUB_TOKEN` 또는 `HUB_TOKEN_FILE` | 토큰, 또는 토큰만 든 파일의 경로 | 켜지지 않는다 |
| `EMBEDDINGS_URL` | 임베딩 서버의 주소. `/v1/embeddings` 는 빼고 적는다 | 켜지지 않는다 |
| `RAG_MODEL` | hub 와 맞춘 모델의 이름 | 켜지지 않는다 |
| `EMBEDDINGS_MODEL` | 임베딩 서버가 그 모델을 부르는 이름 | `RAG_MODEL` 과 같다 |
| `EMBEDDINGS_KEY` 또는 `EMBEDDINGS_KEY_FILE` | 임베딩 서버의 API 키 | 보내지 않는다 |
| `QUESTION_PREFIX`, `PASSAGE_PREFIX` | 모델이 질문과 글 앞에 바라는 말 | 붙이지 않는다 |
| `RAG_DIMENSIONS` | 쓸 차원. 1,024까지 | 1,024 |
| `EMBEDDINGS_BATCH` | 임베딩 서버에 한 번에 보낼 글의 수. 32까지 | 32 |

앞에 붙이는 말은 모델마다 다르다. 틀리면 오류 없이 품질만 떨어진다. KURE-v1 과 bge-m3 는 비워 둔다. 끝의 빈칸까지 그대로 쓰므로 `query: ` 처럼 적는다.

## Mac(M1 Max)

임베딩 서버는 GPU 를 쓰려면 컨테이너 밖에서 돌려야 한다.

1. 임베딩 서버를 설치하고 켠다. 처음 켤 때 모델을 내려받는다.

    ```sh
    brew install text-embeddings-inference
    text-embeddings-router --model-id nlpai-lab/KURE-v1 --hostname 127.0.0.1 --port 8080
    ```

2. 이 레포를 받은 폴더에서 서버를 설치한다.

    ```sh
    cargo install --path . --locked
    ```

3. 토큰을 `~/.config/hub-memo-rag/hub_token` 에 넣고 나만 읽게 한다.

    ```sh
    chmod 600 ~/.config/hub-memo-rag/hub_token
    ```

4. `deploy/net.gumyo.hub-memo-rag.plist` 를 `~/Library/LaunchAgents/` 에 복사하고, `HOME_DIRECTORY` 는 홈 폴더의 경로로, `HUB_ADDRESS` 는 hub 의 주소로 바꾼다.
5. 켠다. 다음부터는 로그인할 때 저절로 켜진다.

    ```sh
    launchctl bootstrap gui/$(id -u) ~/Library/LaunchAgents/net.gumyo.hub-memo-rag.plist
    ```

Mac 이 잠자는 동안에는 색인도 쉰다. 깨어나면 이어 간다.

**oMLX 로 돌리려면** `EMBEDDINGS_URL` 을 oMLX 의 주소로, `EMBEDDINGS_MODEL` 을 oMLX 에 보이는 이름으로 바꾸고, 키를 켰으면 `EMBEDDINGS_KEY_FILE` 도 적는다. oMLX 는 MLX 형식의 모델만 읽으므로 KURE-v1 의 MLX 판이 있어야 한다. 있는지는 확인하지 않았다.

## Linux 서버(i5-10500)

`compose.yml` 이 임베딩 서버(CPU 판)와 이 서버를 함께 띄운다. 밖으로 여는 포트는 없다.

1. `.env.example` 을 `.env` 로 복사하고 `HUB_URL` 과 `RAG_MODEL` 을 적는다. 나머지는 비워 둔다.
2. 토큰을 `secrets/hub_token` 에 넣는다. 컨테이너 안의 사용자가 읽어야 하므로 파일은 열고 폴더를 닫는다.

    ```sh
    chmod 700 secrets && chmod 644 secrets/hub_token
    ```

3. 켠다. 처음에는 모델을 내려받느라 이 서버가 몇 번 다시 시도한다.

    ```sh
    docker compose up -d --build
    ```

## 잘 도는지 보기

기록에 `indexed some memos` 가 나오면 된다. Mac 은 `~/Library/Logs/hub-memo-rag.log`, Linux 는 `docker compose logs rag` 다. 기록에는 개수만 남고 메모의 글은 남지 않는다.

| 기록 | 할 일 |
| --- | --- |
| `the hub refused the token` | 토큰의 권한과 만료를 본다 |
| `the hub works with another model` | `RAG_MODEL` 을 hub 의 모델과 맞춘다 |
| `the server for embeddings did not answer` | 임베딩 서버가 켜졌는지, 주소가 맞는지 본다 |
| `the model answered with ... numbers` | `RAG_DIMENSIONS` 보다 짧은 모델이다. 1,024차원을 내는 모델을 쓴다 |
