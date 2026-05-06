# 系统架构

## 架构总图

```mermaid
flowchart TB
    U["用户 / AI 调度器"]
    A["Workbench UI\n数据导入 / Meta 查看 / DSL 编辑 / HTML 预览"]
    W["wasm Facade\n粗粒度桥接，不承担领域决策"]
    G["数据理解管道\nProfile -> Variable Catalog -> Semantic Hints"]
    D["DSL Compiler Pipeline\nParse -> Validate -> Normalize -> Compile"]
    O["策略编排层\nPolicy Binding -> Policy Resolve -> ResolvedPolicyBundle"]
    S["语义与元数据层\nVariable Catalog / Dataset Semantics / Analysis Set"]
    P["统计策略层\nSummary Policy / Comparison Policy / Missing Data / Estimand"]
    E["执行层\nBuilt-in Stats + Internal Plugins"]
    B["绑定层\nResultBundle -> CellBinding"]
    H["HTML 渲染层\nTable HTML + Provenance Payload"]
    V["前端展示层\nHTML 容器 / 点击交互 / Drawer"]
    X["审计溯源层\nAudit Package / Cell Provenance / Replay"]

    U --> A --> W --> G --> D --> O
    D --> S
    D --> P
    O --> P
    O --> E --> B --> H --> V
    X -.贯穿.-> D
    X -.贯穿.-> E
    X -.贯穿.-> B
    X -.贯穿.-> H
```

## 核心原则

### 1. DSL-first

整个系统以 DSL 为第一入口，而不是以前端表单对象为第一入口。

前端表单、快捷按钮、模板库，都只能是 DSL 的辅助编辑器，不能绕开 DSL 自己形成另一套语义体系。

### 2. Backend-owned computation

所有计算、推断、补全、统计和绑定都归后端。

前端不得承担：

- 变量类型到统计指标的决策
- 统计量计算
- 组间比较判定
- cell provenance 拼装
- 表 HTML 结构的语义推断

### 3. HTML-first but backend-rendered

第一版的强交互输出仍然是 HTML，但 HTML 的语义结构应由后端生成。

前端的责任是：

- 承载 HTML
- 做点击与展开交互
- 展示 provenance、诊断和错误

### 4. Provenance 同源生成

cell 的数值、HTML 结构、provenance payload 必须来自同一次后端执行。

不允许采用“结果后端给一部分，前端再根据本地状态补 provenance”的做法。

## 分层说明

### Workbench 层

负责：

- 数据导入
- meta 属性查看
- DSL 文本编辑
- 语法高亮与提示
- 请求发送
- 错误定位

不负责：

- 业务规则求值
- 统计默认值推断
- 表结构生成

### 数据理解管道

这是 DSL 之前的正式阶段，负责：

1. 数据集接入
2. 数据 profiling
3. 变量统计学类型推断
4. 变量领域用途推断
5. 生成可复用 metadata / semantic hints

这层的目标是把原始数据转成可供 DSL 使用的数据语义对象。

### wasm Facade 层

负责：

- Web 与 Rust `core` 的桥接
- 请求/响应编解码
- 粗粒度流程门面

不负责：

- 保存业务真相
- 重复实现 core 中的决策逻辑

### DSL Compiler Pipeline

这是系统主脑，负责：

1. `parse`
2. `semantic validate`
3. `normalize`
4. `compile to table spec`
5. `compile to execution plan`

建议在这一层明确区分：

- `Source DSL`
- `AST`
- `Normalized DSL`
- `TableSpec`
- `ExecutionPlan`

### 策略编排层

这层位于 DSL 标准化之后、执行计划之前，负责：

- 解析策略引用
- 补全默认策略
- 检查 estimand / 缺失值 / ICE / sensitivity 的兼容性
- 生成执行可消费的 `ResolvedPolicyBundle`

这层不属于插件，也不属于 UI。

### 语义与策略层

这一层负责把临床领域知识显式化，而不是散落在 UI 和执行器里。

重点包括：

- 变量角色识别
- 连续型 / 分类型判定
- 默认统计描述规则
- 缺失值和 estimand 策略
- 组间比较的适用条件

### 执行与绑定层

执行层负责产生结果原子。

绑定层负责把结果原子装配成表格单元格，并把绑定路径、结果 key、策略引用传给后续渲染与 provenance。

### HTML 渲染层

HTML 渲染层不是简单模板层，而是“结果表达层”。

它要负责输出：

- 稳定的 table 结构
- cell 标识
- 可隐藏的 provenance payload
- 适合后续图表联动的语义钩子

## DSL 在项目中的地位

DSL 不是一个附属输入格式，而是整个系统最重要的外部合同之一。

它连接：

- 人工 authoring
- AI 调度
- 后端编译
- 审计回放

因此 DSL 文档、语法实现、AST、编译器和错误模型必须视为同级核心资产。

## 推荐的数据流合同

```text
RawDataset
  -> DatasetProfile
  -> VariableCatalog
  -> DatasetSemanticProfile
  -> SemanticHints
DslDocument
  -> ParsedAst
  -> NormalizedIntent
  -> TableSpec
  -> ExecutionPlan
  -> ResultBundle
  -> BoundTable
  -> RenderedHtmlTable
  -> ProvenanceIndex
```

## 前端与后端的实践约束

### 前端必须坚持

- 先展示数据理解结果
- 只编辑 DSL
- 只渲染后端返回结果
- 只消费 provenance

### 后端必须坚持

- 规则只定义一次
- 先理解数据，再解释 DSL
- 先解析策略，再进入执行
- 默认值只在后端补全
- HTML 与 provenance 同步生成
- 所有诊断可回传到 DSL 源位置

## 下一步架构落地建议

1. 在 `core` 中新增 DSL source / AST / normalized intent 这三层显式对象
2. 在 `render` 中把 `RenderedHtmlTable` 定为正式合同，而不是只返回裸字符串
3. 在 `wasm` 中暴露单一的 `compile_and_render` 类门面
4. 在 `web` 中把 authoring 区域改成 DSL editor，把 preview 区域改成 HTML 容器 + provenance drawer
