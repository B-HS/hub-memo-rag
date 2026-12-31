# hub-memo-rag

b-hub 메모 앱의 글을 검색용 벡터로 바꾸는 서버다. homelab 의 컴퓨터에서 돌고, hub 에 먼저 접속해 일감을 받아 간다. 집의 공유기에 포트를 열 필요가 없다.

![hub-memo-rag 이 하는 일](docs/images/overview.png)

- 메모를 색인할지는 사용자마다 메모 앱의 설정에서 고른다. 처음에는 꺼져 있다.
- 모델은 이 서버가 직접 돌리지 않는다. 같은 컴퓨터의 임베딩 서버를 OpenAI 방식(`/v1/embeddings`)으로 부른다.
- 받은 글은 메모리에만 둔다. 파일이나 기록에 쓰지 않는다.
- 꺼져 있어도 메모 앱은 그대로다. 그동안은 글자로만 찾고, 다시 켜면 밀린 것부터 이어 간다.

hub 쪽은 모두 준비되어 있다. 이 서버를 설치하고 메모 앱의 설정에서 켜면 된다. 실제 모델로는 아직 돌려 보지 않았다. [진행 상태](docs/PROCESS.md)에 남은 일이 있다.

## 문서

- [설치](docs/setup.md): Mac(M1 Max)과 Linux 서버(i5-10500)
- [hub 와 주고받는 약속](docs/contract.md)
- [진행 상태](docs/PROCESS.md)

## 개발

```sh
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
```

시험은 가짜 hub 와 가짜 임베딩 서버를 띄워서 하므로 준비할 것이 없다.
