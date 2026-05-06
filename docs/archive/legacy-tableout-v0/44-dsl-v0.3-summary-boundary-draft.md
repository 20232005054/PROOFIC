# DSL v0.3 草案：Summary 边界与内置 Compare

## 目标

这份文档用于冻结 `summary DSL` 在当前阶段的边界，避免它继续侵占 `contrast` 和 `model` 的语义空间。

当前结论是：

- `summary` 允许轻量 compare
- compare 使用后端内置默认算法
- 当前不在 `summary DSL` 中正式引入 `method / adjust / report`
- 真正的算法 authoring 入口，后续转入 `contrast grammar`

## 核心结论

`summary` 的职责仍然是：

- 描述统计
- 分组展示
- 轻量简单比较

但它不应负责：

- 明确 reference / comparator 定义
- 明确 effect type
- 明确 decision rule
- 明确复杂协变量与模型结构
- 明确报告 slot 组合

这些都应进入后续的 `contrast` 或 `model`。

## 为什么要把 summary 收回来

当前文档主线一直强调：

- `summary` 只允许轻量比较
- 一旦进入 effect/reference/decision rule，就必须切换 grammar

如果继续把 `method / adjust / report` 长在 `summary` 里，会出现两个风险：

1. `summary` 逐步长成半个 `contrast`
2. `summary` 和 `model` 的作者体验边界越来越模糊

因此当前应主动收口：

- `summary` 只保留内置 compare
- compare 的算法选择先由后端内置规则自动处理

## 当前 summary compare 的定位

当前 `summary` 中允许的 compare，应理解成“结果增强”而不是“显式算法 authoring”。

例如：

```text
summary AGE+SEX by TRT01A
  use ADSL
  stats continuous=mean_sd,median_q1q3
  stats categorical=count_pct
  compare by TRT01A method=auto
end
```

这里的 `method=auto` 只是轻量开关，不代表用户已经进入算法定义阶段。

## 后端内置 compare 的建议

当前阶段，`summary compare` 可以统一采用后端内置规则：

- 根据变量类型自动选择简单比较方法
- 对连续变量可结合分布判断，选参数法或非参数法
- 对分类变量走合适的分类比较方法
- 输出：
  - 统计量
  - `P value`
  - 算法名称

这层默认值必须：

- 文档化
- 可审计
- 进入 provenance / execution node

但暂不要求：

- 用户在 `summary DSL` 显式选择方法
- 用户在 `summary DSL` 显式写协变量
- 用户在 `summary DSL` 显式写 report slots

## 当前阶段暂不做的语句

以下语句当前不再视为 `summary DSL v0.3` 的正式范围：

- `method`
- `adjust`
- `report`

它们会保留为后续 `contrast DSL` / `model DSL` 的主要算法 authoring 入口。

## Summary 与 Contrast 的分界线

当前建议冻结如下：

### 仍属于 summary

- 描述统计
- 自动简单 compare
- 输出统计量 / `P value` / 算法名称
- 不要求显式 reference

### 应切换到 contrast

- 指定 reference group
- 指定 comparator group
- 指定 effect / estimate 类型
- 指定 report slots
- 指定协变量调整
- 指定 decision rule

### 应切换到 model

- 指定公式
- 指定 subject / time
- 指定 repeated structure
- 指定 covariance / `ddfm`
- 指定模型家族和复杂输出

## 对前端的影响

当前 workbench 中的算法面板，不应再默认理解为 `summary` 面板。

更合理的方向是：

- `summary` 继续保留轻量 helper 和默认 compare 展示
- 真正的算法面板，后续转为 `contrast / model` 共用

这能避免前端为 `summary` 单独做一套最终会被废弃的算法 authoring 结构。

## 下一步主线

当前建议主线改为：

1. 收稳 `summary` 的内置 compare 和审计链
2. 尽快启动 `contrast grammar`
3. 让 `contrast` 正式承接：
   - `method`
   - `adjust`
   - `report`
4. 等 `contrast` 稳定后，再进入 `model grammar`

这样推进更符合原始文档节奏，也更容易保持：

- `summary`
- `contrast`
- `model`

三者边界清晰。
