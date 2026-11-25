## 무엇을 바꿨나

- 마일스톤/결정: (예: M1, D-06)

## 확인

- [ ] `./verify.sh` 통과 (Windows 영향이 있으면 `--windows`)
- [ ] 새 동작·크래시 수정에 테스트가 있다
- [ ] 입력 파일 경로를 바꿨다면 적대적 입력 테스트를 더했다 (`docs/design/fuzzing-plan.md`)
- [ ] 새 의존성은 `docs/design/tech-candidates.md`에 라이선스 확인과 함께 있다
- [ ] 경쟁 앱 자산·문구를 쓰지 않았다. 새 자산은 `docs/assets.md`에 적었다
- [ ] 성능 목표가 걸리면 측정값을 `docs/design/performance.md`에 적었다
