# TableOut 总纲

## 目标

TableOut 第一版的目标，已经从“做一个前端可配置的制表工作台”调整为“围绕临床统计制表 DSL 的后端驱动系统”。

系统要完成的不是单次页面渲染，而是建立一条可被人和 AI 共同调用的稳定主链：

`DSL -> 语义校验 -> 编译 -> 统计执行 -> 结果绑定 -> HTML 生成 -> provenance 展示 -> 导出`

## 产品定位

TableOut 面向临床试验统计制表，优先服务：

- `summary`
- `contrast`
- `model`

其中第一版最重要的入口，是一套极简、可编排、可审计的 DSL。比如：

```text
summary AGE+SEX by TRT01A
```

这类语句应当能够表达一张完备 summary 表的主意图，再通过简洁配置语句补充统计描述规则、组间比较、缺失值策略和展示约束。

## 核心调整

### 1. DSL 成为一等入口

作者态不再以前端零散表单为中心，而以 DSL 为中心。

前端 authoring 的本质职责，是帮助用户编辑、校验、发送 DSL，而不是在前端本地拼装统计逻辑。

### 2. 计算逻辑全部归后端

所有领域判断、统计执行、表壳编译、结果绑定、HTML 组织、cell provenance 组织，都必须在后端完成。

前端不负责：

- 决定变量该走哪种统计描述
- 计算描述统计结果
- 组装 cell provenance
- 拼接最终表 HTML 语义

### 3. HTML 可以由后端直接生成

第一版可以明确采用“后端生成 HTML 结构，前端负责承载与交互增强”的路线。

这条路线更适合当前目标，因为：

- DSL 到表的语义链路集中在一处
- provenance 能与 cell 结果同源生成
- 后续扩展图表、导出、审计包时更一致
- AI 调度时不必依赖浏览器端隐式逻辑

## 第一版主线

### 主线对象

- `DSL Document`
- `Semantic Catalog`
- `TableSpec`
- `ExecutionPlan`
- `ResultBundle`
- `CellBinding`
- `RenderedHtmlTable`
- `CellProvenance`

### 主线过程

1. 用户或 AI 提交 DSL 文本
2. 后端解析为 AST / IR
3. 结合领域语义和元数据完成校验与补全
4. 编译为表规格与执行计划
5. 运行内建统计或插件
6. 将结果绑定到 cell
7. 生成带 provenance 钩子的 HTML
8. 前端渲染 HTML，并在点击时展示 provenance

## 前后端边界

### 前端

前端只承担三类职责：

- DSL authoring
- 后端返回结果的渲染与交互
- 工作台状态编排

### 后端

后端承担全部核心职责：

- DSL 解析与编译
- 领域语义推断与默认规则决策
- 统计执行与插件调度
- 结果绑定
- HTML 结构生成
- provenance 与审计对象生成

## 为什么这条路线更适合 AI 调度

未来如果要让 AI 软件自动编程或自动出表，最重要的不是“会点很多表单”，而是有一个明确、短小、稳定、可组合的任务语言。

因此 TableOut 的长期核心资产应当是：

- 一套极简 DSL
- 一套稳定 IR
- 一套可审计执行链

UI 只是这条能力链的一个观察与编辑界面，不是能力本体。

## 下一步主线建议

为了兼顾序贯推进和主线稳定，建议下一步严格按下面顺序推进：

1. 先定 `summary DSL` 的核心语法、配置语句和 AST
2. 再定 `summary` 的默认统计规则决策合同
3. 再定 `rendered HTML + hidden provenance payload` 的输出合同
4. 再做前端 DSL 编辑器和 HTML 容器
5. 最后补 contrast / model 的 DSL 扩展
