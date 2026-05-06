# Summary / Contrast 共享骨架重构说明

## 1. 这次重构解决什么

当前系统虽然已经把 `summary` 和 `contrast` 分成两条内容主线，但代码里仍残留两类结构问题：

1. 后端 `contrast` 仍从 `summary intent` 文件借类型，依赖方向不对
2. 前端多个 panel 和 helper 反复复制同一份 authoring snapshot 默认结构，容易继续长偏

这两类问题都会让后续演进出现同一个风险：

- 语义上已经分线
- 结构上却还黏在一起
- 结果就是边界文档越写越清楚，代码却越改越重

## 2. 这次调整的核心原则

### 2.1 共享“原语”，不共享“主对象”

`summary` 和 `contrast` 可以共享：

- `ValueWithOrigin`
- `VariableRef`
- `FilterExprWithOrigin`
- `ReportItemRef`
- `TitleWithOrigin`

但不应共享：

- `NormalizedSummaryIntent`
- `NormalizedContrastIntent`

也就是说，复用应该发生在“基础合同层”，而不是让一个主对象成为另一个主对象的上游模块。

### 2.2 共享“状态工厂”，不共享“混装语义”

前端当前还保留 `DslAlgorithmSnapshot` 这类过渡结构，因此短期内不宜一次性硬拆成两套完整 store。

但至少应先统一：

- 空 snapshot 的创建入口
- panel 默认值的来源
- parser/helper 的初始化方式

这样下一步即使升级成：

- `SummaryAuthoringSnapshot`
- `ContrastAuthoringSnapshot`

也只需要替换工厂和映射层，不会再全项目搜字面量。

## 3. 本次具体落点

### 3.1 后端

新增：

- `crates/core/src/intent/common.rs`

职责：

- 承载 summary / contrast 共用的标准化 intent primitives

效果：

- `contrast` 不再通过 `normalized_summary_intent.rs` 反向取得共享类型
- 后续若补 `model intent`，也可以直接依赖 `intent::common`

### 3.2 前端

新增：

- `apps/web/src/features/workbench/authoringSnapshots.ts`

职责：

- 提供 `createEmptyDslBindingSnapshot`
- 提供 `createEmptyDslAlgorithmSnapshot`

效果：

- `TableWorkbenchSurface`
- `SummaryAuthoringPanel`
- `ContrastAuthoringPanel`
- `AlgorithmWorkbenchPanel`
- `dslAuthoringHelpers`

都不再自己内联一份默认结构

## 4. 从设计模式角度怎么看

这次采用的是两个很明确的模式：

### 4.1 Shared Kernel

`intent/common.rs` 属于典型的共享内核。

它只放低波动、跨主线复用、语义稳定的对象，不放任何主线专属决策。

这样可以避免：

- `summary` 成为事实上的“父模块”
- `contrast` 变成“借壳扩展”

### 4.2 Factory / Composition Root

`authoringSnapshots.ts` 属于轻量工厂层。

它把默认状态创建从组件本体里抽走，让 panel 只关心展示和交互，不再兼做状态结构定义点。

这能减少：

- 多处默认值漂移
- 新字段补全遗漏
- 不同 panel 默认语义不一致

## 5. 下一步主线建议

建议按下面顺序继续推进，而不是再回到局部修补：

1. 把前端 `DslAlgorithmSnapshot` 升级为：
   - `SummaryAuthoringSnapshot`
   - `ContrastAuthoringSnapshot`
2. 把 `AlgorithmWorkbenchPanel` 重新命名为更明确的共享子面板，例如 `SharedMethodReportPanel`
3. 在后端补 `summary simple comparison` 与 `contrast builtin provider` 的共享 comparison kernel
4. 再把 `summary_contracts` 的前端快照类型补齐，形成和 `contrast_contracts` 对称的调试/诊断结构

## 6. 当前结论

`summary` 和 `contrast` 的科学整合方式，不是重新并回一个大对象，而是：

- 主对象分开
- 共享原语下沉
- 共享状态入口集中
- 执行内核逐步复用

这样才能同时满足：

- 语义边界清晰
- 代码复用真实有效
- 后续能继续顺着主线演进，而不是再经历一轮“长大后再拆”的重复重构
