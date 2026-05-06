# Profile Domain 协议最小草案

## 目标

这份文档专门回答三个问题：

1. `VariableDomainProfile` 最小应该长什么样
2. `domain_evidence` 最小应该保留什么
3. `ProfileReviewPacket.domain_focus` 为什么需要，以及最小应该带什么

这份草案的原则只有一条：

- 尽量简化结构
- 去掉冗余
- 把“正式合同”和“证据上下文”分开

## 当前落地状态

当前代码已经按这份最小草案完成第一轮收口：

- Rust `value_domain` 已去掉 resolved domain 内部的冗余字段
- `CompileDslRequest.variable_domains` 已改为按变量名索引的 map
- `ProfilePayload` 已正式增加 `domain_evidence`
- `ProfileReviewPacket` 已正式增加 `domain_focus`
- profiling 已开始对 `treatment / visit / population` 生成第一版 metadata merge

当前仍未完成的部分是：

- 外部 metadata codelist 真实接入
- 把当前内建 metadata provider 替换成项目级 metadata registry
- `domain_overrides` 的存储与编辑

## 核心结论

`profile` 里与 domain 相关的对象，建议只保留三层：

1. `variable_previews`
2. `variable_domains`
3. `domain_evidence`

三者分工必须清楚：

- `variable_previews` 回答“数据里看到了什么，方便人写 DSL”
- `variable_domains` 回答“系统最终认定可供编译消费的正式值域是什么”
- `domain_evidence` 回答“这个正式值域是怎么得出来的”

不要再让一个对象同时承担：

- preview
- resolved contract
- 审计证据

否则字段会越堆越多。

## 一、`VariableDomainProfile` 最小结构

因为 `variable_domains` 本身已经是：

```text
BTreeMap<String, VariableDomainProfile>
```

所以 `VariableDomainProfile` 内部不需要再重复保存 `variable`。

推荐最小结构：

```text
VariableDomainProfile {
  domain_kind
  levels
  source
}
```

其中：

- `domain_kind`: `categorical | ordinal | binary | flag`
- `levels`: 最终 resolved levels
- `source`: `profiled_data | metadata_codelist | merged`

推荐的 level 结构也尽量收紧：

```text
DomainLevel {
  value
  label
  order
}
```

## 为什么只保留这三个字段

因为它是正式合同，职责应该单一。

编译链真正需要的只是：

- 有哪些 level
- 显示什么 label
- 按什么顺序展开
- 这个 domain 大体来自哪里

它不需要直接关心：

- observed count
- metadata 原始条目
- merge note
- positive value 推断过程

这些都属于证据层，不属于 resolved contract。

## 为什么不把 `observed_count` 放进 `levels`

因为这会把“证据”混进“合同”。

一旦 metadata-only level 被保留在 resolved domain 中：

- 它没有 observed count
- 但它仍然是合法 level

这时 `levels` 内再塞 `observed_count`，语义就会混乱。

所以建议：

- `levels` 只保留编译期真正需要的字段
- counts、merge 解释放进 `domain_evidence`

## 二、`domain_evidence` 最小结构

`domain_evidence` 也建议按变量名建 map：

```text
BTreeMap<String, DomainEvidence>
```

这样内部也不需要重复 `variable` 字段。

推荐最小结构：

```text
DomainEvidence {
  observed_levels?
  metadata_levels?
  notes?
  preferred_positive_value?
}
```

其中：

### 1. `observed_levels`

回答“原始数据里实际观察到了什么”。

```text
ObservedLevel {
  value
  count
}
```

### 2. `metadata_levels`

回答“metadata / codelist 里定义了什么”。

```text
MetadataLevel {
  value
  label
  order
}
```

### 3. `notes`

只保留必要的 merge 说明。

例如：

- 保留了 metadata-only visit levels
- 使用 metadata 顺序覆盖 observed 顺序
- 当前缺少 metadata，只能退回 observed domain

### 4. `preferred_positive_value`

这个字段只对 `population` / `flag` 类变量重要。

之所以放在 evidence，而不是 resolved domain，是因为：

- 它主要服务 helper、AI review、人工修订
- 它不是 row/column member 展开本身所必需的字段

## 一个完整例子

以 `AVISIT` 为例。

### resolved contract

```json
{
  "domain_kind": "categorical",
  "source": "merged",
  "levels": [
    { "value": "SCR", "label": "Screening", "order": 1 },
    { "value": "Baseline", "label": "Baseline", "order": 2 },
    { "value": "Week 4", "label": "Week 4", "order": 3 },
    { "value": "Week 8", "label": "Week 8", "order": 4 },
    { "value": "Week 12", "label": "Week 12", "order": 5 }
  ]
}
```

### evidence

```json
{
  "observed_levels": [
    { "value": "Baseline", "count": 120 },
    { "value": "Week 4", "count": 118 },
    { "value": "Week 8", "count": 110 }
  ],
  "metadata_levels": [
    { "value": "SCR", "label": "Screening", "order": 1 },
    { "value": "Baseline", "label": "Baseline", "order": 2 },
    { "value": "Week 4", "label": "Week 4", "order": 3 },
    { "value": "Week 8", "label": "Week 8", "order": 4 },
    { "value": "Week 12", "label": "Week 12", "order": 5 }
  ],
  "notes": [
    "保留 metadata-only visit levels，用于稳定 shell 和列轴展开。"
  ]
}
```

这个拆法的好处是：

- compiler 只看 resolved contract
- AI / 人工 review 需要解释时再看 evidence
- contract 不被 counts 和原始 metadata 污染

## 三、为什么 `domain_focus` 要存在

`domain_focus` 的目的不是多造一层对象。

它的目的只有一个：

- 把 AI 需要判断的 domain 上下文裁到最小

如果把全部 `domain_evidence` 和全部 `variable_domains` 都发给 AI，会有三个问题：

1. token 浪费
2. AI 注意力被低价值变量分散
3. 容易对无关变量提出多余修改

所以 `domain_focus` 不是 profile 存储层对象，而是 review packet 的裁剪视图。

## `domain_focus` 最小结构

推荐：

```text
DomainFocusItem {
  variable
  role
  domain
  evidence
}
```

说明如下：

- `variable`: 必须有，因为 review packet 不是 map
- `role`: 说明当前为什么要审它，例如 `treatment | visit | population`
- `domain`: 直接放 resolved `VariableDomainProfile`
- `evidence`: 只放这一变量对应的 `DomainEvidence`

不要再拆成：

- `resolved_levels`
- `observed_levels`
- `metadata_levels`
- `resolved_source`

这些字段在 packet 里平铺会重复 `domain` 和 `evidence` 里的内容。

因此最小 packet 结构可以是：

```text
ProfileReviewPacket {
  dataset_name
  profile_name
  user_goal
  dataset_summary
  dataset_semantic_summary
  focus_variables
  domain_focus
  sample_rows
  notices
}
```

其中：

```text
domain_focus: DomainFocusItem[]
```

## 一个最小 `domain_focus` 例子

```json
[
  {
    "variable": "AVISIT",
    "role": "visit",
    "domain": {
      "domain_kind": "categorical",
      "source": "merged",
      "levels": [
        { "value": "SCR", "label": "Screening", "order": 1 },
        { "value": "Baseline", "label": "Baseline", "order": 2 },
        { "value": "Week 4", "label": "Week 4", "order": 3 },
        { "value": "Week 8", "label": "Week 8", "order": 4 },
        { "value": "Week 12", "label": "Week 12", "order": 5 }
      ]
    },
    "evidence": {
      "observed_levels": [
        { "value": "Baseline", "count": 120 },
        { "value": "Week 4", "count": 118 },
        { "value": "Week 8", "count": 110 }
      ],
      "metadata_levels": [
        { "value": "SCR", "label": "Screening", "order": 1 },
        { "value": "Baseline", "label": "Baseline", "order": 2 },
        { "value": "Week 4", "label": "Week 4", "order": 3 },
        { "value": "Week 8", "label": "Week 8", "order": 4 },
        { "value": "Week 12", "label": "Week 12", "order": 5 }
      ],
      "notes": [
        "当前希望 AI 判断 visit 是否应保留 metadata-only levels。"
      ]
    }
  }
]
```

## 四、三类对象如何分工

### `variable_previews`

给人看，辅助 authoring。

适合放：

- `sample_values`
- `top_values`
- `positive_value_candidates`

不适合放：

- 最终 level 顺序合同
- metadata 合并后的正式 domain

### `variable_domains`

给编译链看，必须稳定、瘦身、可复用。

适合放：

- `domain_kind`
- `levels`
- `source`

不适合放：

- counts
- merge 说明
- 原始 metadata 明细

### `domain_evidence`

给 review、审计、override 看。

适合放：

- observed levels
- metadata levels
- notes
- preferred positive value

不适合直接成为 compiler 主输入。

## 五、关键轴怎么优先治理

建议只优先把三类变量做成 first-class：

1. `treatment`
2. `visit`
3. `population`

原因不是它们更“重要”而已，而是它们会直接驱动表结构。

### `treatment`

至少治理：

- arm 列表
- label
- 顺序

### `visit`

至少治理：

- visit 列表
- visit 顺序
- metadata-only visit 是否保留

### `population`

至少治理：

- flag levels
- `preferred_positive_value`
- helper 默认条件

## 六、推荐的最小落地顺序

1. 在文档和代码里冻结最小 `VariableDomainProfile`
2. 新增最小 `DomainEvidence`
3. 先只为 `treatment / visit / population` 产出 evidence
4. `resolved_profile.variable_domains` 改为 merged contract
5. `ProfileReviewPacket` 增加 `domain_focus`

## 最后结论

这次协议调整不应把结构做大，而应把职责切开。

推荐坚持下面这个最小口径：

- `variable_previews` 负责 preview
- `variable_domains` 负责 resolved contract
- `domain_evidence` 负责解释 contract 的来源
- `domain_focus` 只是 review packet 里的裁剪视图，不是新的存储主对象

这样既能支撑下一步 `treatment / visit / population` 治理，也不会把 profile 结构继续做复杂。
