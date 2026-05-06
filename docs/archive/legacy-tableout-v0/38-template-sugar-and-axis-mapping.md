# 模板语法糖与 AxisSpec 映射规划

## 背景

当前 `summary` DSL 已经具备：

- `summary ... by ...`
- `population / visit / where`
- `stats / show / compare`

同时，后端已经引入：

- `row_axis_spec`
- `column_axis_spec`
- `TableLayoutGraph`

这意味着系统已经具备承接复杂表结构的骨架，但作者层输入仍然偏底层：

- 简单表可以写
- 复杂表后续可通过 axis DSL 表达
- 但临床里大量“成熟表型”还缺少一个高层入口

因此，需要规划“模板作为 DSL 语法糖”的路线。

## 核心判断

模板可以做，而且值得做，但必须满足下面三条：

1. 模板不是 renderer 指令
2. 模板不是绕过 DSL/normalize/builder 的捷径
3. 模板最终必须归一到 `AxisSpec`

也就是说，模板的职责不是直接生成 HTML / RTF / Word，而是：

- 生成默认 `row_axis_spec`
- 生成默认 `column_axis_spec`
- 生成默认 `page_axis_spec`
- 生成默认 `stats / show / compare` 策略补丁

最终主链必须保持为：

`DSL 模板语法糖 -> normalize/template resolver -> AxisSpec -> layout graph -> renderer`

## 为什么要做模板语法糖

临床里有大量重复表型，不适合每次都从零写完整 axis：

- 基线特征表
- 纵向疗效表
- AE SOC/PT 表
- lab summary / shift table
- forest subgroup 表

这些表的共性是：

- 结构模式稳定
- 变量名、visit、measure bundle 会变化
- 行列层次常常是“成熟套路”

因此，如果作者或 AI 每次都显式写完整 axis：

- 冗长
- 容易出错
- 提示词难写

而模板语法糖可以把“成熟套路”收束成更短、更稳的表达。

## 语法设计原则

模板语句不要和原始 DSL 差异太大。

原因不是美观，而是工程稳定性：

- AI 更容易学习与生成
- 作者更容易从普通 `summary` 迁移
- parser 与 normalize 的改动更可控

因此不建议一开始引入完全不同风格的新块，例如：

```text
summary_template baseline_table
  ...
end
```

更推荐贴近现有 `summary` 结构的轻量语法：

```text
summary AGE+SEX by TRT01A
  layout baseline
end
```

或：

```text
summary CHG by TRT01A
  layout longitudinal_efficacy
  visit AVISIT = "Week 12"
end
```

这类语法的优势是：

- 保留 `summary ... by ...` 主体
- 模板只是一个 config stmt
- 作者仍然能继续写 `show / compare / population / visit`

## 模板与 axis DSL 的关系

模板不能替代 axis DSL，它们负责的层次不同。

### 模板

负责快速选择一个成熟表型。

例如：

- `layout baseline`
- `layout longitudinal_efficacy`

模板适合定义：

- 默认列层顺序
- 默认行层顺序
- 默认 measure bundle
- 默认 compare / total 摆放方式

### axis DSL

负责在模板之上做显式覆盖或完全自定义。

例如未来：

```text
summary CHG by TRT01A
  layout longitudinal_efficacy
  columns visit AVISIT -> group TRT01A -> measure estimate, ci95
end
```

含义应是：

- 先加载模板默认结构
- 再由显式 `columns ...` 覆盖模板的 column axis

因此，二者关系应是：

- 模板提供默认结构
- axis DSL 提供精确覆盖

## 模板的技术落点

模板不应存放在前端。

模板应该放在后端 Rust，因为它最终服务的是：

- HTML
- RTF
- Word / DOCX
- XLSX

这些输出都必须共用同一份结构语义。

建议目录：

```text
crates/core/src/templates/
  mod.rs
  registry.rs
```

后续如果模板增多，再拆成：

```text
crates/core/src/templates/
  mod.rs
  registry.rs
  summary/
    baseline.rs
    longitudinal_efficacy.rs
    ae_soc_pt.rs
```

## 模板调用位置

模板不应在 renderer 调用。

正确位置是 normalize 链路附近：

```text
DSL / UI / AI 输入
  -> parse
  -> normalize
  -> template resolver
  -> AxisSpec
  -> layout graph builder
  -> HTML / RTF / Word renderer
```

也可以理解为：

- 模板属于“意图层”
- 不属于“渲染层”

## 模板输出合同

模板最终应输出这几类信息：

```ts
type SummaryTemplatePreset = {
  name: string;
  description: string;
  row_axis_spec: AxisSpec;
  column_axis_spec: AxisSpec;
  page_axis_spec?: AxisSpec | null;
  default_stats?: StatsPolicyPatch | null;
  default_show?: ShowPolicyPatch | null;
  default_compare?: ComparePolicyPatch | null;
};
```

这里最关键的是：

- 模板直接产 `AxisSpec`
- 模板不直接产 HTML
- 模板不直接控制 DOM

## 模板与 provenance / inspector

模板一旦参与结构生成，就必须可追踪。

因此 `NormalizedSummaryIntent` 需要保留：

- `template_ref`

同时 `AxisSpec` 需要保留：

- `source_plan.producer`
- `source_plan.template_name`
- `mapping_rules`

这样 Inspector 后续才能解释：

- 这一层是模板默认生成的
- 还是作者显式覆盖的
- 还是默认规则推导的

## 模板的价值判断

我认为值得做，原因有三点：

### 1. 高复用

临床表型重复度很高，模板收益直接且持续。

### 2. 更适合 AI 生成

AI 用短模板名比手写复杂多层 axis 更稳定。

### 3. 更适合渐进演进

先用模板快速打通复杂表，再逐步开放 axis DSL 覆盖，不会一下把 DSL 做得过重。

## 风险判断

模板最容易出问题的地方有三个：

### 1. 模板变成黑箱

如果模板只给结果，不给结构来源，用户会不知道为什么表会长成那样。

解决方式：

- 模板必须落到 `AxisSpec`
- provenance / inspector 必须能看到模板来源

### 2. 模板和 axis DSL 两套体系割裂

如果模板一套逻辑，axis DSL 一套逻辑，后面 normalize 会越来越难维护。

解决方式：

- 模板和 axis DSL 最终都归一到同一份 `AxisSpec`

### 3. 模板语法过重

如果模板语句和现有 DSL 差异太大，AI 和作者都更容易出错。

解决方式：

- 先采用 `layout <template_name>` 这类轻量 config stmt
- 不引入大块新语法

## 推荐推进顺序

建议按下面顺序推进：

1. 先在 `NormalizedSummaryIntent` 增加 `template_ref`
2. 在 `crates/core/src/templates/` 建 registry 骨架
3. 文档冻结“模板只产 `AxisSpec`”的架构边界
4. 在 DSL AST / parser 中新增轻量语法：
   `layout baseline`
5. 在 normalize 中新增“模板 preset -> AxisSpec”生成器
6. 再增加 axis DSL 显式覆盖能力
7. 最后再考虑前端模板选择 UI 和用户自定义模板

## 当前建议

当前阶段建议：

- 先做文档与合同
- 先做 `template_ref` 与 registry 骨架
- 不急着一次性做完整模板系统
- parser 新语法与 normalize 融合应放在下一阶段

这样既不打断当前 layout graph 主线，也为后面的复杂临床表保留了稳定入口。
