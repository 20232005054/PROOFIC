# Contrast Canonical Compare / Paired 语法

## 目的

这份文档收敛 `contrast` 主线里比较语义的写法，避免 `compare strategy ...` 与 `compare reference ...` 两套表达同时存在。

## 结论

`compare` 与 `paired` 都采用单一规范写法。

### compare

```tdsl
compare pairwise
compare trend
compare all_vs_control reference "Placebo"
compare reference "Placebo" vs "High Dose"
```

### paired

```tdsl
paired AVISIT
paired pairwise
paired trend
paired all_vs_control reference "Baseline"
paired reference "Baseline" vs "Week 12"
```

## 语义约束

1. `pairwise` 和 `trend` 只有策略语义，不携带 reference/comparator。
2. `all_vs_control` 只需要 reference。
3. `reference ... vs ...` 表示显式 reference/comparator 对。
4. `compare` 和 `paired` 互斥，同一个 contrast block 里只保留一条主比较语句。
5. 任何时刻都不应同时保留两套 compare 语句。

## 兼容性

当前 parser 仍兼容旧写法 `compare strategy ...` 与 `paired strategy ...`，但 authoring 写回只输出 canonical 形式。

## UI 映射

- `Reference vs` 对应 `compare reference ... vs ...`
- `All vs control` 对应 `compare all_vs_control reference ...`
- `Pairwise` 对应 `compare pairwise`
- `Trend` 对应 `compare trend`
- `Paired` 模块同理

## 实施原则

1. DSL 写回必须是单句 canonical 形式。
2. UI 只负责收集比较模式和成员，不再拼接半句语义。
3. 切换 compare / paired 模式时，另一组语句会被清理掉，避免同 block 同时出现两套比较逻辑。
4. normalize / compiler 继续沿用现有内部语义结构，尽量不再扩出新的分支名。
