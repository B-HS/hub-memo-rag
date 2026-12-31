# 설치

준비할 것은 세 가지다.

1. 임베딩 서버. 모델을 돌리는 프로그램이고, 같은 컴퓨터에서 돈다.
2. hub 의 콘솔에서 만든 API 토큰. 권한은 `all:memo:index` 하나만 고른다.
3. 이 서버

모델은 `nlpai-lab/KURE-v1`(5.7억, MIT)로 시작한다. 한국어 검색으로 더 학습한 bge-m3 이고, hub 가 처음에 쓰는 모델이다.

**아직 실제 모델로 돌려 보지 않았다.** 아래의 설치는 임베딩 서버의 안내와 이 레포의 시험을 보고 적은 것이다. M1 Max 와 i5-10500 에서 걸리는 시간과 쓰는 메모리도 모른다.

## Mac(Apple Silicon)

임베딩 서버는 GPU 를 쓰려면 컨테이너 밖에서 돌려야 한다. 두 서버를 모두 로그인할 때 저절로 켜지게 한다. 밖으로 여는 포트는 없고, 임베딩 서버도 이 Mac 안에서만 닿는다(`127.0.0.1:28080`).

준비물은 [Homebrew](https://brew.sh) 와 [Rust](https://rustup.rs), 모델을 둘 디스크 2.3GB 다.

1. 임베딩 서버를 설치한다.

    ```sh
    brew install text-embeddings-inference
    ```

2. 레포를 받는다.

    ```sh
    git clone https://github.com/B-HS/hub-memo-rag.git
    cd hub-memo-rag
    ```

3. hub 의 콘솔에서 토큰을 만든다. **API 토큰 > 토큰 발급**에서 만료는 1년, 권한은 관리 기능의 **메모 색인**(`all:memo:index`) 하나만 고른다. 관리자 계정에만 보인다. 토큰은 한 번만 보인다.
4. 터미널에서 토큰을 붙여 넣는다. 화면에는 보이지 않는다. `~/.config/hub-memo-rag/hub_token` 에 나만 읽게 저장한다.

    ```sh
    deploy/mac/token.sh
    ```

5. 두 서버를 설치하고 켠다. 처음에는 모델을 내려받는다. 그동안 이 서버는 1분까지 쉬었다가 다시 시도한다.

    ```sh
    deploy/mac/install.sh https://<hub 의 주소>
    ```

6. 확인한다. 모델을 다 받을 때까지는 아직 답하지 않는다고 나온다.

    ```sh
    deploy/mac/check.sh
    ```

7. 메모 앱의 **설정 > AI > 찾는 방법**에서 **뜻으로도 찾기**를 켠다. 켜기 전에는 이 서버로 아무 글도 오지 않는다.

Mac 이 잠자는 동안에는 색인도 쉰다. 깨어나면 이어 간다. 밀린 조각을 만드는 동안 들어온 질문은 1.5초를 넘기기 쉽다. 그런 질문은 글자로만 찾고, 다 만든 뒤에는 뜻으로도 찾는다.

| 하고 싶은 것 | 명령 |
| --- | --- |
| 토큰 바꾸기 | `deploy/mac/token.sh`. 저장하고 이 서버를 다시 켠다 |
| 새 판으로 올리기 | `git pull` 뒤에 `deploy/mac/install.sh https://<hub 의 주소>` |
| 끄기 | `launchctl bootout gui/$(id -u)/net.gumyo.hub-memo-rag`, 이어서 같은 명령을 `net.gumyo.hub-memo-embeddings` 로 |
| 지우기 | 끈 뒤 `~/Library/LaunchAgents/net.gumyo.hub-memo-*.plist` 와 `~/.config/hub-memo-rag` 를 지우고, 콘솔에서 토큰을 폐기한다 |

끄거나 지워도 메모는 그대로다. 글자로만 찾게 된다.

**oMLX 로 돌리려면** `~/Library/LaunchAgents/net.gumyo.hub-memo-rag.plist` 의 `EMBEDDINGS_URL` 을 oMLX 의 주소로 바꾸고, `EMBEDDINGS_MODEL` 에 oMLX 에 보이는 이름을 더한다. 키를 켰으면 `EMBEDDINGS_KEY_FILE` 도 적는다. oMLX 는 MLX 형식의 모델만 읽으므로 KURE-v1 의 MLX 판이 있어야 한다. 있는지는 확인하지 않았다.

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

1. 메모 앱의 **설정 > AI > 찾는 방법**에 "준비하는 서버의 마지막 연결"이 지금 시각으로 보인다. 토큰과 연결이 맞다는 뜻이다.
2. 같은 곳의 "준비한 메모"가 늘어나 전체와 같아진다.
3. 메모에 없는 낱말로 뜻이 비슷한 질문을 한다. 답 위에 "글자로만 찾았습니다"가 없으면 뜻으로 찾은 것이다.

이 서버의 기록에는 `indexed some memos` 가 나온다. Mac 은 `~/Library/Logs/hub-memo-rag.log`, Linux 는 `docker compose logs rag` 다. 기록에는 개수만 남고 메모의 글은 남지 않는다. Mac 의 임베딩 서버의 기록은 `~/Library/Logs/hub-memo-embeddings.log` 다.

| 기록 | 할 일 |
| --- | --- |
| `the hub refused the token` | 토큰의 권한과 만료를 본다. 만료되었으면 새로 만들어 넣는다. 넣고 이 서버를 다시 켜지 않으면 5분 뒤에 옛 토큰으로 다시 시도한다 |
| `the hub works with another model` | `RAG_MODEL` 을 hub 의 모델과 맞춘다 |
| `the server for embeddings did not answer` | 임베딩 서버가 켜졌는지, 주소가 맞는지 본다 |
| `the model answered with ... numbers` | hub 는 1,024차원만 받는다. 그보다 짧은 모델이다. 1,024차원 이상을 내는 모델을 쓴다 |

## 설정

Mac 의 설치 스크립트와 `compose.yml` 이 필요한 값을 넣는다. 모델이나 임베딩 서버를 바꿀 때 본다.

| 이름 | 뜻 | 없으면 |
| --- | --- | --- |
| `HUB_URL` | hub 의 주소. `https://` 여야 한다 | 켜지지 않는다 |
| `HUB_TOKEN` 또는 `HUB_TOKEN_FILE` | 토큰, 또는 토큰만 든 파일의 경로 | 켜지지 않는다 |
| `EMBEDDINGS_URL` | 임베딩 서버의 주소. `/v1/embeddings` 는 빼고 적는다 | 켜지지 않는다 |
| `RAG_MODEL` | hub 와 맞춘 모델의 이름 | 켜지지 않는다 |
| `EMBEDDINGS_MODEL` | 임베딩 서버가 그 모델을 부르는 이름 | `RAG_MODEL` 과 같다 |
| `EMBEDDINGS_KEY` 또는 `EMBEDDINGS_KEY_FILE` | 임베딩 서버의 API 키 | 보내지 않는다 |
| `QUESTION_PREFIX`, `PASSAGE_PREFIX` | 모델이 질문과 글 앞에 바라는 말 | 붙이지 않는다 |
| `EMBEDDINGS_BATCH` | 임베딩 서버에 한 번에 보낼 글의 수. 32까지 | 32 |

앞에 붙이는 말은 모델마다 다르다. 틀리면 오류 없이 품질만 떨어진다. KURE-v1 과 bge-m3 는 비워 둔다. 끝의 빈칸까지 그대로 쓰므로 `query: ` 처럼 적는다.

벡터는 앞의 1,024차원만 쓴다. 더 긴 벡터를 내는 모델은 앞부분만 잘라 쓸 수 있게 학습한 것이어야 한다.
