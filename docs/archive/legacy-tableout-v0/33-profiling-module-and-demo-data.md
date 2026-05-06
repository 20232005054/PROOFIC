# Profiling 模块与 Demo ADSL 主线

## 目标

这份文档记录当前已经落地的 profiling 模块和 demo ADSL 数据主线。

## 当前实现

当前已增加：

- `crates/core/src/profiling/mod.rs`
- `tableout_core::profile_dataset`
- `tableout_wasm::profile_dataset`
- 前端 demo 数据源 `adslMock.ts`
- 前端 `indexedDB` registry 与最小 workbench 原型

当前 `value_domain / profiling` 结构也已按最小协议草案收口：

- `VariableDomainProfile` 只保留 resolved contract 所需字段
- `ProfilePayload` 已区分 `variable_previews / variable_domains / domain_evidence`
- `ProfileReviewPacket` 已增加 `domain_focus`
- profiling 已开始接入第一版 metadata merge
- 当前 metadata merge 仍是内建 provider，不是外部 metadata registry
- profiling 接口已增加可选 `project_metadata` 输入位

## profiling 当前输出

后端 profiling 当前已经正式收成：

- `StoredProfile`

## 当前启发式分析范围

### 技术类型

- `IntegerLike`
- `DecimalLike`
- `StringLike`
- `DateLike`
- `DateTimeLike`

### 统计学分析类型

- `Continuous`
- `Categorical`
- `Binary`
- `Ordinal`
- `DateTime`
- `IdLike`
- `FlagLike`

这里已经明确一个方向：

- `Count` 不应继续作为 profiling 的默认强主类型
- 它更适合作为后续 analysis hint 或方法选择提示

### 领域提示

- `subject_identifier`
- `treatment_variable`
- `population_flag`
- `visit_variable`
- `site_variable`
- `country_variable`
- `region_variable`
- `baseline_characteristic`
- 以及若干保守 fallback 候选

## Demo ADSL

前端 demo 数据当前通过代码生成，而不是手工维护超大静态 csv。

当前特征：

- 默认 `320` 例
- `46` 个变量
- 包含治疗组、analysis set、人口学和基线变量

## 当前限制

- profiling 还是启发式版本
- 还没有读取正式 label 元数据
- 还没有缺失模式和 ICE 候选事件的深入分析
- 还没有把 profiling 结果接进前端真实面板
- 还没有把 `raw_data_ref` 和 `profile_name` 接进前端 `indexedDB` registry
- AI 协作合同刚刚冻结，但还没有接入真实模型调用链
- `variable_domains` 当前主要还是来自 profiled data
- `variable_domains` 已开始并入第一版 metadata codelist merge，但范围目前只覆盖关键轴
- 当前 metadata 来源还是内建受控术语推断，不是项目级外部 metadata/codelist
- `StoredProfile` 已正式承接 domain evidence，但 `domain_overrides` 还未接入

## 下一步建议

1. 把当前内建 metadata provider 外提成可替换 registry 接口
2. 优先补齐 `treatment / visit / population` 的项目级 metadata/codelist 输入
3. 让 `source = merged` 不再只依赖内建规则，而能真正承接外部 metadata
4. 再把 `domain_overrides` 接到 profile editor 与 AI 建议流
5. 把 demo ADSL 接到前端数据导入面板
6. 再把 profiling 结果接到 DSL 草稿生成逻辑
