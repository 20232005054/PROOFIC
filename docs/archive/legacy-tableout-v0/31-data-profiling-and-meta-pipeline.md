# 数据首轮分析与 Meta 管道

## 目标

这份文档定义数据导入后的第一轮分析机制。

核心目标是把：

- 原始数据

转成：

- 可持久化
- 可编辑
- 可复用
- 可审计

的数据语义对象。

## 关键判断

`profile ADSL from "adsl.csv"` 这类语句是对的，而且足够简洁。

它适合承担“数据 onboarding”动作，而不应该塞进 `summary` 语句内部。

系统应明确区分两类动作：

### 1. Profiling / Ingest 动作

例如：

```text
profile ADSL from "adsl.csv"
end
```

### 2. Table DSL 动作

例如：

```text
summary AGE+SEX by TRT01A
  use ADSL
end
```

前者生成 profile，后者消费 profile。

## 最重要的设计原则

profiling 的输出不应只是一次 API response。

它必须成为系统里的正式对象。

我建议这个对象定义为：

`StoredProfile`

## 为什么必须是对象，而不是临时响应

如果 profiling 只是一次响应：

- 每次都可能重新猜
- 用户修正无处保存
- DSL 无法稳定引用
- provenance 无法说明“这张表基于哪版 profile”

所以正确设计应当是：

- `RawDataset` 是资产
- `StoredProfile` 也是资产

## 推荐对象：StoredProfile

建议正式收口为：

```text
StoredProfile {
  profile_name
  dataset_name
  raw_data_ref
  file_path
  profiling_version
  notices
  inferred_profile
  overrides
  resolved_profile
}
```

## 为什么这版结构更合理

这里最关键的是：

- 顶层不要再平铺 `dataset_profile / variable_catalog / dataset_semantic_profile`
- 否则会和 `inferred / override / resolved` 三层重复

更清楚的结构是：

```text
ProfilePayload {
  dataset_profile
  variable_catalog
  dataset_semantic_profile
  variable_semantic_hints
  variable_previews
  variable_domains
  domain_evidence
}
```

于是：

- `inferred_profile` 是机器原始结果
- `overrides` 是人工修正
- `resolved_profile` 是系统最终对外暴露结果

## 这个对象为什么是最优解

### 1. 简洁

不是一堆分散 response，而是一个中心对象。

### 2. 可存储

profiling 一次生成，多次复用。

### 3. 可编辑

用户发现识别错误后，可以修正 profile，而不改原始数据。

### 4. 可审计

可以知道：

- 当前 profile 是哪一版
- 哪些属性是系统猜的
- 哪些属性是人工覆盖的

### 5. 可直接供 DSL 消费

后续 `use ADSL` 实际上就是引用这个 profile。

## ProfilePayload 里什么是必要的

建议只保留四个核心切片：

### 1. DatasetProfile

回答：

- 数据集名称
- 行数
- 列数
- 主键候选
- 缺失概况
- 数据集类别猜测

### 2. VariableCatalog

回答每个变量：

- 名称
- 标签
- 技术表示类型
- 统计学分析类型
- 主领域角色

这里有一个收口原则：

- `StoredProfile` 顶层已经有 `dataset_name`
- `ProfilePayload` 也已经处于某个确定 dataset 上下文里

所以变量级目录对象不应继续重复携带 `dataset_name`。

这样能减少：

- profile 存储冗余
- AI packet token 消耗
- 前端 editor 的重复字段负担

### 3. DatasetSemanticProfile

回答整个数据集：

- dataset class
- grain
- subject id variable
- treatment variable
- visit variable
- population variables

### 4. VariableSemanticHints

回答每个变量：

- 候选角色
- 置信度
- 推断依据
- 是否已被人工覆盖

### 5. VariablePreviews

这是为了 authoring 阶段真正可用而补上的轻量切片。

它回答：

- 非缺失数
- 缺失数
- 唯一值个数
- 样本值
- 高频值及频数

这层很重要，因为统计 authoring 时用户经常需要先知道：

- `ITTFL` 到底写的是 `Y/N`
- 还是 `1/0`
- 还是 `True/False`

如果没有这层，前端就只能盲写过滤条件。

但这里也要明确边界：

- `VariablePreviews` 用于帮助 authoring
- 它不直接产出表格
- 表格仍然必须经过 DSL 编译主线生成

这里还需要进一步收紧语义边界：

- `VariablePreviews` 只负责“观测到什么”
- `variable_domains` 负责“系统正式认定哪些 levels 可用于 authoring / compile / shell”

也就是说：

- `sample_values`
- `top_values`
- `positive_value_candidates`

都属于 preview 视图，不应继续承担正式 domain 合同。

对于 flag / population 类变量，`VariablePreviews` 还应进一步补一层：

- `positive_value_candidates`
- `preferred_positive_value`

例如从值域里优先识别：

- `Y`
- `YES`
- `TRUE`
- `1`

这样前端 helper 在写 `population` 时就能优先使用 profile 推断结果，而不是长期把 `Y` 写死在 UI 层。

### 6. VariableDomains

这是这次需要明确升级的重点。

`variable_domains` 不应再被理解成“从 profiled data 顺手提取的 observed levels 列表”，而应升级成：

- profile 层正式输出的值域合同
- 默认供 compiler / shell / binding / authoring helper 共同消费
- 优先服务关键分析轴：
  - treatment
  - visit
  - population

推荐语义改成：

```text
VariableDomainProfile {
  variable
  domain_kind
  levels
  source
  observed_levels?
  metadata_levels?
  merge_notes?
}
```

其中：

- `levels` 是系统最终对外暴露、可直接消费的 resolved domain
- `observed_levels` 保留 profiled data 里真实出现过的 levels
- `metadata_levels` 保留 metadata / codelist 给出的合法 levels
- `source` 标记最终值域来自 `profiled_data / metadata_codelist / merged`
- `merge_notes` 用来解释为什么某些 level 虽未观察到，但仍保留在正式 domain 中

这样才能同时满足两类需求：

1. authoring 时知道数据里实际看到了什么
2. compile 时知道业务上允许出现什么

否则 `visit`、`treatment`、`population flag` 这类变量一旦某个 level 在当前导入数据中暂未出现，shell 与最终结果就会长期不稳定。

## 必要性判断

你提到的四类输出：

- `DatasetProfile`
- `VariableCatalog`
- `DatasetSemanticProfile`
- `VariableSemanticHints`

我认为都是必要的，但它们不应平铺成四个顶层 API 概念，而应作为 `ProfilePayload` 的四个切片。

## 可编辑性的最佳设计

不要直接覆盖机器原始推断结果。

应采用三层结构：

### 1. inferred profile

系统初次 profiling 的原始结果。

### 2. overrides

用户或项目管理员的人工修正，只保存改动。

### 3. resolved profile

系统最终对外暴露、供 DSL 和执行层消费的结果。

这样做的好处是：

- 原始推断不丢
- 人工修改可追踪
- 重跑 profiling 时仍能保留人工修正

## 输入输出应该怎么设计

### A. Profiling 命令输入

```text
ProfileDatasetCommand {
  dataset_name
  raw_data_ref
  file_path
  csv_text
  project_metadata?
}
```

### B. Profiling 产物

```text
StoredProfile
```

这里的 `project_metadata` 指的是项目级 metadata JSON 最小协议。

它的作用不是替代 profile，而是作为 profile 的外部先验输入，优先补充：

- treatment
- visit
- population

### C. Profiling 命令输出

```text
ProfileDatasetResult {
  profile_name
  profile
}
```

`notices` 已经收进 `StoredProfile`，因为它本身就是 profile 的组成部分。

## 这次协议为什么需要升级

之前的协议更像：

- 读入数据
- 产出一个 profiling snapshot
- 后面各层复用这个 snapshot

这条主线在第一版是成立的，但现在已经不够。

因为后续 compile / shell / reconciliation 真正依赖的不只是：

- 变量名
- observed values

而是：

- observed evidence
- metadata evidence
- 系统合并后的正式 domain 结论

所以 `StoredProfile` / `ProfilePayload` 需要从“首轮画像快照”升级成“可供后续编译链稳定消费的 profile 资产”。

更直接地说：

- profile 不再只是 ingest 阶段的副产物
- profile 现在是 compile 阶段的正式输入合同之一

## 推荐的协议调整

推荐按下面的口径理解下一版 `ProfilePayload`：

```text
ProfilePayload {
  dataset_profile
  variable_catalog
  dataset_semantic_profile
  variable_semantic_hints
  variable_previews
  variable_domains
  domain_evidence
}
```

其中：

- `variable_previews` 继续保存观测统计和 authoring 辅助信息
- `variable_domains` 改成“resolved merged domain”
- `domain_evidence` 保存 merge 所需的证据切片，至少覆盖：
  - observed domain
  - metadata codelist
  - merge diagnostics / notes

这样做的好处是：

1. `compile` 不必临时再去拼 observed + metadata
2. `shell`、`binding`、`AI review` 看到的是同一份正式 domain
3. metadata 变更后，只需重算 profile resolved 层，不必把域合并逻辑散落到多个阶段

## 对 `StoredProfile` 三层结构的影响

三层结构本身不需要推翻，但每层 payload 的语义需要更明确：

### 1. inferred profile

- 保存 profiling 阶段的机器识别结果
- 可以先只有 observed domain
- 也可以包含首轮 metadata 读入结果

### 2. overrides

- 保存人工或 AI 对语义角色、标签、domain merge 决策的修正
- 这层后续不应只覆盖 `dataset_semantic_profile`
- 对关键轴位还应允许覆盖 domain 选择或 level 顺序

### 3. resolved profile

- 这是 DSL / compiler / shell / binding 正式消费的 profile
- 其中的 `variable_domains` 应默认已经完成 observed + metadata merged
- treatment / visit / population 优先保证这层稳定

## `use ADSL` 的真正含义

将来 `use ADSL` 最准确的语义应当是：

使用：

- `ADSL` 原始数据
- 以及 `ADSL` 当前版本的 `StoredProfile`

## 与 AI 协作的关系

`StoredProfile` 的三层结构也正好适合作为 AI 协作底座：

- `inferred_profile` 保留机器初始识别
- `overrides` 统一承接人工和 AI 的修正
- `resolved_profile` 由系统确定性生成

因此后续 AI 不应直接返回完整 `resolved_profile`，而应只返回最小 `ProfileOverridePatch`。

而不是单纯“选一个文件名”。

## 如果还没 profile 过怎么办

建议采用下面规则：

### 1. 如果已有 StoredProfile

直接复用。

### 2. 如果没有

自动触发 profiling。

### 3. 如果 profiling 后用户修正过

优先使用 `resolved_profile`。

## 关于变量类型：为什么不应把 count 作为默认强类型

临床研究里很少有变量天然就应该在 profiling 阶段被判成 `count`。

更常见的是：

- 连续变量但记录为整数
- ordinal score
- category code
- 某变量在特定分析里被指定走 count 类方法

所以：

`count` 不应作为 profiling 默认主类型。

它更适合作为：

- analysis hint
- method choice hint
- 后续人工指定的分析角色

## 最佳架构结论

从高一层的设计维度看，TableOut 不应只有：

- `DSL compiler`

还应有：

- `StoredProfile pipeline`

也就是系统至少有两类核心资产：

1. `RawDataset`
2. `StoredProfile`

前者提供原始证据，后者提供可压缩、可复用、可编辑的数据理解结果。

## 下一步建议

1. 先把 `variable_domains` 从“observed levels”升级成“observed + metadata merged”的正式合同
2. 优先补齐 `treatment / visit / population` 三类关键轴的 metadata codelist 接入
3. 在 `ProfilePayload` 中显式区分 preview、resolved domain、domain evidence
4. 再扩 `overrides`，让人工和 AI 能修正关键轴的 domain merge 决策
5. 保持 `use ADSL` 继续绑定到 profile，而不是回退到裸文件名
