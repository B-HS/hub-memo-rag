# 진행 상태

## 서버의 뼈대 (2026-12-29)

- [x] hub 와 주고받는 약속: [contract.md](contract.md)
- [x] 일감을 받아 벡터를 올리는 서버. 질문 먼저, 실패하면 쉬었다 다시, 모델이 못 받는 글은 따로 알림
- [x] 가짜 hub 와 가짜 임베딩 서버로 하는 시험, CI
- [x] Mac 과 Linux 서버에 설치하는 법: [setup.md](setup.md)

## 남은 일

순서는 b-hub 의 `docs/memory/memo/design.md` 에 있는 단계 번호를 따른다.

- [ ] b-hub H2, H5: 본문 저장과 검색. 색인할 글이 여기서 생긴다
- [ ] b-hub H22: 조각과 벡터의 표, `/rag/work` 와 `/rag/results`, `all:memo:index` 권한
- [ ] 실제 모델로 빠르기와 메모리 재기. M1 Max 와 i5-10500 의 값은 아직 재지 않았다
- [ ] 한국어 메모와 질문 100쌍으로 모델 견주기. 더 큰 KURE-v3 를 돌릴 임베딩 서버가 있는지도 본다
