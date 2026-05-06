# 项目级 Metadata JSON 最小协议

## 目标

这份文档定义第一版项目级 metadata 文件的最小协议。

它的定位不是：

- 完整 CRF
- 完整 define.xml 映射
- 独立于 profile 的另一套大而全元数据系统

它的定位是：

- 给 profiling 提供项目级先验
- 优先稳定 `treatment / visit / population`
- 作为 `observed data -> resolved profile` 之间的一层外部输入

## 核心原则

第一版只保留两块：

1. `dataset_semantics`
2. `variable_metadata`

不要一开始就扩到：

- derivation
- 完整 label registry
- 全变量全字段治理
- CRF 页面级对象

否则协议会快速膨胀，反而难落地。

## 顶层结构

推荐最小 JSON：

```json
{
  "dataset_semantics": {
    "treatment_variable": "TRT01A",
    "visit_variable": "AVISIT",
    "population_variables": ["SAFFL", "ITTFL", "EFFFL", "PPSFL"]
  },
  "variable_metadata": {
    "TRT01A": {
      "levels": [
        { "value": "Placebo", "label": "Placebo", "order": 0 },
        { "value": "Low Dose", "label": "Low Dose", "order": 1 },
        { "value": "High Dose", "label": "High Dose", "order": 2 }
      ]
    },
    "AVISIT": {
      "levels": [
        { "value": "Screening", "label": "Screening", "order": 0 },
        { "value": "Baseline", "label": "Baseline", "order": 1 },
        { "value": "Week 4", "label": "Week 4", "order": 2 },
        { "value": "Week 8", "label": "Week 8", "order": 3 },
        { "value": "Week 12", "label": "Week 12", "order": 4 }
      ]
    },
    "SAFFL": {
      "levels": [
        { "value": "Y", "label": "Included", "order": 0 },
        { "value": "N", "label": "Excluded", "order": 1 }
      ],
      "preferred_positive_value": "Y"
    }
  }
}
```

## 字段说明

### 1. `dataset_semantics`

这是数据集级别的项目先验。

第一版只允许：

- `treatment_variable`
- `visit_variable`
- `population_variables`

原因很简单：

- 这三个字段已经直接进入 DSL helper、shell 和 compile 主链
- 先把关键轴治理稳定，比先做全量 metadata 更重要

### 2. `variable_metadata`

这是变量级 metadata map。

key 直接用变量名。

第一版每个变量只保留：

- `levels`
- `preferred_positive_value`

其中：

- `levels` 主要服务 `treatment / visit`
- `preferred_positive_value` 主要服务 `population`

## `levels` 的最小结构

```json
{ "value": "Week 12", "label": "Week 12", "order": 4 }
```

只保留：

- `value`
- `label`
- `order`

不要在这里放：

- observed count
- merge note
- source

这些应由 profile 运行时生成，而不是存回项目级 metadata 文件。

## 为什么不用更复杂的结构

因为这个文件的目标不是“解释一切”，而是“给 profile 一个稳定先验”。

它回答的是：

- 哪个变量是关键轴
- 关键轴 levels 应怎么排
- population flag 的正向值是什么

这已经足够支撑第一阶段 merge。

## 与 profile 的关系

项目级 metadata 不是替代 profile。

它和 profile 的关系应该是：

```text
observed data
  + project metadata
  + overrides
  -> resolved profile
```

也就是说：

- project metadata 提供先验
- profile 仍然保存 observed evidence
- override 仍然负责人工或 AI 的局部修正

## 与 profile override 的分工

两者不要混淆。

### 项目级 metadata

适合表达：

- 正式 arm 顺序
- 正式 visit 顺序
- population 正向值约定

### profile override

适合表达：

- 这次识别错了，临时修正
- 某批数据的局部例外
- 人工确认后的少量改动

如果所有内容都只靠 profile override，项目级先验就会长期缺位。

## 当前代码接入方式

当前 profiling 接口已增加可选输入位：

```text
ProfileDatasetCommand {
  dataset_name
  raw_data_ref
  file_path
  csv_text
  project_metadata?
}
```

行为如下：

1. 如果传入 `project_metadata`
   - 优先使用其中的 `dataset_semantics`
   - 优先使用其中的 `variable_metadata[*].levels`
   - 优先使用其中的 `preferred_positive_value`
2. 如果没有传入
   - 回退到当前内建 metadata provider
3. 最终统一写入：
   - `resolved_profile.variable_domains`
   - `resolved_profile.domain_evidence`

## 当前边界

当前仍是第一版：

- 外部 metadata 由调用方直接传 JSON
- 还没有独立文件仓库或 registry
- 还没有 define.xml / CRF 自动抽取
- 还没有 `domain_overrides`

但这条协议已经足够让系统开始承接“项目级先验”。

## 推荐下一步

1. 在前端或导入流程增加一个可选 `study_metadata.json` 入口
2. 先只要求用户填写 `treatment / visit / population`
3. profiling 时把该 JSON 透传给 `project_metadata`
4. 后续如果需要，再增加 AI 辅助生成这个 JSON 草稿

## 结论

第一版最合适的外部 metadata 形态，不是 CRF 全量建模，也不是 UI 手工一点点填。

而是：

- 一个小的项目级 JSON
- 只覆盖关键轴
- 进入 profiling 作为先验
- 最终并入 resolved profile

这样成本最低，也最符合当前主线。
