# Preview 表级上下文展示规则

## 背景

当前 preview 表在 table 之外同时展示了三类信息：

- 当前表真正激活的分组与过滤条件
- 数据集 profile 推断出来的 population 候选
- 数据集 metadata 中的 treatment / visit / grain / subject id

这三类信息混在一起后，用户看到的是“数据集知道什么”和“这张表用了什么”的叠加结果，不利于快速判读表意。

## 本次收敛原则

preview 旁边只展示**会直接影响当前表解释**的上下文，不再展示原始 profile / metadata 清单。

保留：

- `By`
- `Population`
- `Visit`
- `Filter`

移除：

- `Profile Population Variables`
- `Metadata Treatment`
- `Metadata Visit`
- `Grain`
- `Subject ID`

## 判断规则

### 1. `By` 始终展示

`By` 属于表头解释的一部分，不是附属 metadata，因此固定展示在标题下方。

### 2. `Population` 只在当前表实际命中时展示

命中顺序：

1. DSL 显式 `population`
2. 若没有显式 `population`，则从 `where` 中识别是否引用了 profile 的 `population_variables`

一旦识别成功，该条件提升为 `Population` 展示，不再重复落入通用 `Filter`。

### 3. `Visit` 只在当前表实际命中时展示

命中顺序：

1. DSL 显式 `visit`
2. 若没有显式 `visit`，则从 `where` 中识别是否引用了 profile 的主 `visit_variable`

一旦识别成功，该条件提升为 `Visit` 展示，不再重复落入通用 `Filter`。

### 4. `Filter` 只承接剩余的 `where`

除去已经被提升为 `Population` / `Visit` 的条件后，剩余 `where` 才以 `Filter` 展示。

这保证：

- 用户能看到这张表额外施加了什么限制
- 不会把同一条件在多个位置重复展示

## 位置规则

这些上下文不再放在 table footer，而是统一放在标题下方。

原因：

- `By` / `Population` / `Visit` / `Filter` 都属于读表前就应该明确的解释上下文
- footer 更适合脚注、导出附注或审计补充，而不是主阅读路径

## 当前实现约束

后端现在输出 `context_items`，HTML preview 只消费这一份正式合同。

这样可以保持：

- 后端统一决定展示语义
- 前端只负责承载和点击 provenance
- 后续扩展 page axis、多 visit、模板 preset 时，不需要继续改散落的字符串模板

## 后一步开发建议

建议按主线继续推进：

1. 把 `context_items` 扩展到更多表型，而不是回到前端拼接 metadata
2. 若后续引入 page axis / column axis visit，应补“主轴上下文”和“过滤上下文”的分层合同
3. 若 inspector 需要解释“为何某个 where 被提升成 Population / Visit”，应在 provenance 中补充分类原因，而不是重新把原始 metadata 暴露回 preview
