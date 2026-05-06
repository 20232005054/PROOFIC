# Profile 与 AI 协作合同

## 目标

这份文档定义 profile 与 AI 的协作方式。

核心目标不是让 AI 直接改完整 profile，而是让 AI：

- 读取足够少但足够有判断力的上下文
- 返回最小修改集
- 与前端人工编辑共用同一条 override 主线

## 核心判断

最优模式不是：

- AI 直接返回完整 `resolved_profile`

而是：

- AI 读取 `ProfileReviewPacket`
- AI 返回 `ProfileOverridePatch`
- 系统把 patch 合并进 `StoredProfile.overrides`
- 系统自己重新计算 `StoredProfile.resolved_profile`

这样做的原因很明确：

- `resolved_profile` 必须由软件确定性生成
- AI 更适合做判断和建议，不适合做最终编排
- patch 远比整份 profile 更容易审计、回滚和人工复核

## 两条编辑路线

系统后续要长期维护两条路线，但底层必须统一：

### 1. 人工编辑路线

前端 profile editor 直接编辑：

- dataset 级 override
- variable 级 override

最终写入：

- `StoredProfile.overrides`

### 2. AI 编辑路线

系统把精简后的 review packet 发给 AI。

AI 返回：

- `ProfileOverridePatch`

系统校验后合并进：

- `StoredProfile.overrides`

## 为什么两条路线必须统一

如果人工编辑和 AI 编辑分别维护自己的结果对象，后面会出现：

- 审计口径不一致
- provenance 来源混乱
- 回滚机制变复杂
- 同一个变量可能出现两套“最终解释”

所以架构上必须坚持：

- 两条路线都只写 `overrides`
- 最终 `resolved_profile` 只由系统计算

## 给 AI 的输入不要直接发 StoredProfile

不建议把完整 `StoredProfile` 原样发给 AI。

原因：

- 冗余字段太多
- token 浪费
- 容易让 AI 修改未关注字段
- 不利于聚焦关键判断

## 正式输入对象：ProfileReviewPacket

建议 AI 只接收：

```text
ProfileReviewPacket {
  dataset_name
  profile_name
  user_goal
  dataset_summary
  dataset_semantic_summary
  domain_focus
  focus_variables
  sample_rows
  notices
}
```

## 设计原则

### 1. 只保留 AI 真正需要判断的信息

例如：

- 数据集概要
- 当前推断的数据集语义
- 重点变量的类型、角色和 hints
- 少量但有代表性的样本行

### 2. 不重复发送上下文

既然 packet 已经是 `ADSL` 的上下文：

- 变量级对象里不必反复带 `dataset_name`

### 3. 样本行不要用“前 N 行”思维

更稳的做法是组合：

- 前几行
- 缺失值代表行
- 不同 treatment / population / visit 组合的代表行

第一版可先控制在：

- `10` 到 `30` 行

### 4. 重点变量要显式裁剪

`focus_variables` 应只包含：

- 人工当前正在看的一组变量
- 或系统认为高价值的一组变量

例如：

- `TRT01A`
- `SAFFL`
- `ITTFL`
- `AVISIT`
- `AGE`
- `SEX`

但对这一轮问题，仅靠 `focus_variables` 已经不够。

因为 AI 需要判断的不只是“哪个变量像 treatment / visit / population”，还包括：

- observed levels 是什么
- metadata codelist 说合法 levels 是什么
- 两者是否应该合并
- 哪些未观察 levels 仍要保留给 shell / compile

所以 review packet 里建议显式增加一层 `domain_focus`。

## 新增输入切片：`domain_focus`

推荐结构：

```text
DomainReviewItem {
  variable
  semantic_role
  resolved_source
  observed_levels
  metadata_levels
  resolved_levels
  merge_notes
}
```

第一阶段不用覆盖全部变量。

只需要优先发关键轴：

- treatment
- visit
- population

这样 AI 才能判断：

- `visit` 是否应该保留未观察到但在 codelist 中合法的访视
- `population` 是否应把 `Y/N`、`Yes/No`、`1/0` 归到同一正向语义
- `treatment` 是否应以 metadata 顺序覆盖 observed 顺序

## AI 返回格式要不要再简化

可以，而且更适合第一阶段。

虽然系统内部仍然统一使用：

- `ProfileOverridePatch`

但不必强迫 AI 直接学会 patch 的完整结构。

更适合 AI 的第一版输出可以是：

- `ProfileSuggestionBatch`

它本质上只是“字段变更建议列表”。

```text
ProfileSuggestionBatch {
  dataset_changes: DatasetFieldSuggestion[]
  variable_changes: VariableFieldSuggestion[]
}
```

例如：

```json
{
  "dataset_changes": [
    {
      "field": "visit_variable",
      "value": "AVISIT",
      "reason": "值域更像访视。"
    }
  ],
  "variable_changes": [
    {
      "variable": "AVISIT",
      "field": "semantic_role",
      "value": "visit_variable",
      "reason": "常见取值是 Baseline / Week 12。"
    }
  ]
}
```

这比直接返回 patch 更容易写提示词，也更容易让 AI 学会规则。

## 系统内部正式输出对象：ProfileOverridePatch

系统接收到 `ProfileSuggestionBatch` 后，再整理成：

- `ProfileOverridePatch`

也就是说：

- AI 可以返回 suggestion batch
- 软件负责把 suggestion batch 规范化成 patch
- patch 再并入 `StoredProfile.overrides`

正式 patch 结构仍然保持：

```text
ProfileOverridePatch {
  dataset_semantic_profile
  variable_overrides
  domain_overrides?
}
```

它与前端人工编辑的存储目标一致，只是来源不同。

这里的新增点是：

- `variable_overrides` 继续覆盖标签、类型、角色
- `domain_overrides` 专门覆盖值域 merge 决策

这样能避免把 domain 相关修改硬塞进变量标签或语义角色字段里。

## 为什么 patch 模式更高效

### 1. token 更少

AI 只需要返回修改点。

### 2. 漂移更少

没改的字段不会被 AI 重新抄写一遍。

### 3. 更容易校验

系统只需要校验 patch 是否合法。

### 4. 更适合人工 review

用户可以明确看到：

- 改了哪些字段
- 为什么改

对 domain merge 来说，这一点尤其重要。

因为这类修改往往不是“字段换个值”这么简单，而是：

- 新增了 metadata level
- 调整了 level 顺序
- 保留了未观察 level
- 指定了 preferred positive value

## 示例

### AI 输入示意

```yaml
dataset_name: ADSL
profile_name: ADSL.profile
user_goal: 检查 treatment、population 和 visit 变量是否识别正确
dataset_summary:
  row_count: 320
  column_count: 46
  dataset_class_guess: adsl
dataset_semantic_summary:
  grain: subject
  subject_id_variable: USUBJID
  treatment_variable: TRT01A
  visit_variable: null
  population_variables: [SAFFL, ITTFL, EFFFL, PPSFL]
domain_focus:
  - variable: TRT01A
    semantic_role: treatment_variable
    resolved_source: merged
    observed_levels: [Placebo, Drug A]
    metadata_levels: [Placebo, Drug A]
    resolved_levels: [Placebo, Drug A]
  - variable: AVISIT
    semantic_role: visit_variable
    resolved_source: merged
    observed_levels: [Baseline, Week 4, Week 8]
    metadata_levels: [Screening, Baseline, Week 4, Week 8, Week 12]
    resolved_levels: [Baseline, Week 4, Week 8]
    merge_notes:
      - 当前 profile 尚未保留 metadata-only levels，建议复核
focus_variables:
  - name: TRT01A
    analysis_type: Categorical
    semantic_role: treatment_variable
  - name: AVISIT
    analysis_type: Categorical
    semantic_role: grouping_candidate
sample_rows:
  - row_index: 1
    values:
      USUBJID: 01-001
      TRT01A: A
      AVISIT: Baseline
      SAFFL: Y
```

### AI 输出示意

```json
{
  "dataset_semantic_profile": {
    "visit_variable": "AVISIT"
  },
  "variable_overrides": {
    "AVISIT": {
      "semantic_role": "visit_variable",
      "analysis_type": "Categorical"
    }
  }
}
```

## 系统侧职责

AI patch 回来后，系统至少要做三件事：

### 1. 校验

检查：

- 变量名是否存在
- 枚举值是否合法
- dataset 级字段是否允许改写

### 2. 合并

把 patch 合并到：

- `StoredProfile.overrides`

### 3. 重算

重新生成：

- `StoredProfile.resolved_profile`

## 当前代码落点

当前 `crates/core/src/profiling/mod.rs` 已增加：

- `ProfileReviewPacket`
- `ProfileSuggestionBatch`
- `ProfileOverridePatch`
- `build_profile_review_packet`
- `suggestions_to_override_patch`
- `apply_override_patch`

这意味着后续前端可以先做最小版本：

- 人工编辑器直接改 override
- AI 建议按钮发 review packet 给模型
- 模型回 patch 后，系统统一应用 patch

## 下一步建议

1. 增加 `patch validator`，限定 AI 只能改白名单字段
2. 在前端增加 profile diff 面板，展示 inferred / override / resolved 三层差异
3. 再把 `indexedDB` registry 接起来，让 `raw_data_ref` 与 `profile_name` 真正闭环
