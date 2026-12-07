# chu-op

메이플스토리 추가옵션 목표를 달성하려면 환생의 불꽃(또는 추가옵션 재설정)을 평균 몇 번 써야
하는지 계산합니다.

## 사용법

```sh
just tui      # 계산기
just plot kind=armor level=160 str=1 attack=3 all_stat=10 target=120   # 그림 (out/curve.png)
just plot     # 계산기에서 저장한 CSV 로 그림
just verify   # 계산 검증 (verify/results.md)
```

계산기는 장비 종류, 레벨, 환산치(STR 1 = 1, 공격력 1 = 3, 올스탯 1% = 10 같은 식)와 목표
환산치를 묻고, 불꽃 종류별 평균 사용 횟수를 보여 줍니다. 추가옵션 재설정은 메소도 같이
나옵니다.

- 무기는 공격력/마력 추옵을 수치가 아닌 단계(예: 6단계 이상)로 겁니다.
- 데몬 어벤져는 최대 HP 를 단계로 겁니다.
- 평균 1만 회를 넘는 목표는 표와 그림에서 뺍니다.

`just plot` 에 쓰는 항목: `kind`(weapon / armor), `level`, `demon_avenger`(0 / 1),
`attack_tier`, `hp_tier`, `target`, 그리고 환산치 `str` `dex` `int` `luk` `all_stat`,
방어구의 `attack` `magic`, 무기의 `damage` `boss_damage`. `all_stat` 은 적지 않으면 10 입니다.

계산 방식은 [docs/model.md](docs/model.md) 에 있습니다.
