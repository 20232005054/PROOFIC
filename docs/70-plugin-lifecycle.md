# 插件生命周期

## 目标

这份文档定义 TableOut 内部插件的生命周期、注册方式和版本治理。

## 生命周期阶段

1. 定义
2. 注册
3. 校验
4. 执行
5. 结果归一化
6. 绑定到表
7. 审计记录
8. 版本演进

## 关键对象

- PluginManifest
- PluginExecutionRequest
- PluginResultBundle
- Unified Result Bundle

当前执行主线已补入一层更细的通用计划合同：

- `PluginExecutionRequest`
- `PluginExecutionPlan`
- `PluginInputBinding`
- `PluginOutputSchema`
- `PluginCapabilityDescriptor`
- `PluginProjectionSlot`

这层的目的不是提前把所有模型都写死，而是把“插件需要什么输入、会产出什么结果维度和统计字段”正式化。

对于 `contrast`，当前主线已经进一步落到：

- `CompiledContrastContract`
- `ContrastExecutionPlan`
- `TableSpec`
- `ResultBindingSpec.projection_contract`

也就是插件计划里的 output schema，已经不只是停留在 executor 内部，而是会正式投影到 final/export 可消费的壳对象里。

## 当前执行计划合同

### 1. `PluginExecutionRequest`

当前 request 直接承接两份上游正式合同：

- `summary_contract`
- `binding_contract?`

也就是：

- compiler 负责给出结构稳定的 planned members
- binding 负责给出 planned/actual 对账状态
- plugin executor 不再从 intent/axis 入口零散重建表结构

### 2. `PluginExecutionPlan`

当前 plan 至少包含：

- `plugin_key`
- `family`
- `readiness`
- `inputs`
- `outputs`
- `diagnostics`

其中 `readiness` 很关键：

- `ready`
- `partial`
- `blocked`

这样 summary 类插件可以直接 ready，而回归 / MMRM / 生存模型即使当前输入还不完整，也能先生成部分计划和结果 schema，而不是退回到黑箱字符串。

### 2.1 capability 与 projection slot

为了让前端直接读取算法能力，并把修改稳定回写 DSL，当前插件生命周期里还应正式承接：

- `PluginCapabilityDescriptor`
  - 回答某个 `method` 能选什么输入、能调什么参数、能报什么 report item
- `PluginProjectionSlot`
  - 回答当前 `report` 默认对应几列，每列包含哪些统计字段

这两个对象的职责不同：

- capability 是“可配置能力视图”
- projection slot 是“当前配置下的默认列结构”

## report item 与 projection slot

当前系统应采用下面这条规则：

- `report` 直接决定默认 slot 数量
- 每个 report item 对应一个 slot
- slot 内可以包含 1 个或多个统计字段

例如：

- `report lsmean_ci`
  - 1 个 slot
  - 字段: `lsmean + ci_lower + ci_upper`
- `report lsmean, ci`
  - 2 个 slot
  - 第 1 个 slot: `lsmean`
  - 第 2 个 slot: `ci_lower + ci_upper`

这样前端在编辑算法输出时，不需要再猜“这是 1 列还是 2 列”，只需编辑 report item 列表并回写 DSL。

### 2.2 contrast 的 projection binding

`contrast` 比 `summary` 更依赖 projection slot 的稳定性，因为：

- `estimate_ci`
  - 默认是一列
- `estimate, ci`
  - 默认是两列

所以当前 binding 层已经补了第二份正式合同：

- `BindingProjectionContract`

它至少包含：

- `planned_slots`
- `actual_slots`
- `reconciliation`

export/final 只消费这份合同，不再自己重推 report 列结构。

### 3. 输入角色

当前输入不再只是“传几个变量名”，而是按角色表达：

- `response_variable`
- `analysis_variable`
- `group_variable`
- `covariate`
- `subject_variable`
- `time_variable`
- `visit_variable`
- `filter`
- `metric`
- `policy`
- `contrast`

这样后续接：

- 单因素
- 多因素
- 回归
- MMRM / LMM
- 生存模型

时，可以继续沿同一套输入角色扩展，而不是每个插件各发明一套参数协议。

### 4. 输出 schema

当前输出也不再只是“返回一串结果”，而是按：

- `semantic_role`
- `dimensions`
- `value_fields`

来表达。

例如：

- summary cell
- model coefficient
- contrast estimate
- survival estimate

而 `value_fields` 可以统一容纳：

- `estimate`
- `standard_error`
- `confidence_interval_lower`
- `confidence_interval_upper`
- `p_value`
- `count`
- `percent`
- `degrees_of_freedom`
- `hazard_ratio`
- `odds_ratio`
- `lsmean`

这使得后续即使出现：

- 直接效应 / 间接效应
- 新系数名
- 自定义模型统计量

也只需要在结果字段或动态维度上扩展，而不是推翻整个 plugin executor。

## 当前内建插件族群

结合现有 `crates/core/src/plugins` 目录，当前插件族群可以先按下面方式组织：

- `summary_simple_comparison`
  - summary 轻量比较
  - 适合 baseline / descriptive summary 内的简单比较增强
- `ancova`
  - 协方差分析
  - 典型用于调整后组间比较
- `anova`
  - 方差分析
  - 典型用于多组比较和重复测量变体
- `linear_regression`
  - 线性回归
  - 典型用于连续结局建模
- `logistic_regression`
  - logistic 回归
  - 典型用于二分类结局
- `cox_regression`
  - Cox 生存分析
  - 典型用于时间到事件结局
- `mixed_effects`
  - 混合效应模型 / MMRM / LMM
  - 典型用于纵向重复测量与模型结果表
- `survival`
  - 生存分析辅助能力
  - 可用于 survival 相关结果组织

### 章节落位建议

插件章节后续可以按“家族”继续展开，而不是按单个算法零碎散写：

1. 统计描述类
2. 组间比较类
3. 回归模型类
4. 纵向/混合模型类
5. 生存分析类

## 生命周期原则

### 1. 插件只负责算

插件不负责最终排版，不负责 HTML 结构，不负责脚注编号。

也不负责定义临床问题本身。

Estimand、缺失值、ICE、sensitivity 的默认值和兼容性校验，应在 plugin 之前由策略编排层完成。

### 2. 结果必须可归一化

插件结果必须能进入统一结果通道，再进入 binding/render。

插件输入应当已经包含：

- 已解析 policy bundle
- 已选定分析数据输入
- 已标准化算法参数

### 3. 版本必须显式

任何影响计算或输出结构的变更都应提升版本。

### 4. 失败必须可降级

插件失败不能把整个 workbench 卡死，必须能记录失败原因并给出可审计回退路径。

## 插件加载与包体积策略

当前旧主线里，`crates/core/src/plugins` 下的插件是 core 内置模块。

这种方式开发快，但有一个明确风险：

```text
tableout-wasm depends on tableout-core
  -> tableout-core includes builtin plugins
  -> reachable builtin execution code may enter the same wasm package
```

当统计方法只有少数几个时可以接受；当后续有几十个统计方法、模型算法或外部 Rust 统计包时，不能继续把所有 executor 都编进一个 `tableout-wasm`。

推荐将 plugin 拆成三层。

### 1. Manifest 层

Manifest 必须轻量，适合常驻加载。

职责：

- plugin key
- plugin family
- capability descriptor
- input roles
- parameter schema
- output schema
- version
- compatibility
- loading hint

Manifest 可以进入：

```text
report-shared
tableout-core
figureout-core
```

原因是 UI 需要不执行算法也能知道：

- 某个 pattern 支持哪些 method
- 某个 method 需要哪些变量
- 某个 method 可以报告哪些 result item
- 某个 block 当前还缺什么输入

### 2. Adapter 层

Adapter 负责把系统统一合同转换为插件输入输出。

职责：

- `ResultAtom` 输入输出适配
- dataset view 适配
- policy bundle 适配
- diagnostics / provenance 适配

Adapter 可以按 plugin family 分组：

```text
plugins/
  summary/
  comparison/
  regression/
  mixed_effects/
  survival/
```

Adapter 不应直接生成 HTML、Plotly 或 table cell。

### 3. Executor 层

Executor 是真正重的统计实现。

它应支持按需加载，不应默认跟随 `tableout-wasm` 常驻。

推荐形态：

```text
crates/
  stats/
    hypothesis-tests/
    hypothesis-tests-wasm/
    linear-models/
    linear-models-wasm/
    survival/
    survival-wasm/
    mixed-models/
    mixed-models-wasm/
    kernel/
```

或者更细：

```text
crates/
  stats-ancova-wasm/
  stats-cox-regression-wasm/
  stats-mmrm-wasm/
```

选择粒度的原则：

- 统计 crate 不加 `tableout` / `figureout` 前缀，避免 executor 被某个展示模块绑定
- 按需加载粒度是 package，不是 crate 源码目录里的单个 Rust function。`stats-hypothesis-tests-wasm` 被加载后，包内的 `ttest.*` 都会进入同一个 wasm 包。
- 常用、轻量、依赖少的假设检验可以合入 `stats/hypothesis-tests`，例如 `ttest.*`、简单非参数检验或基础列联表检验。
- 体积大、依赖重、使用频率低的统计应单独成包，不应进入 `stats/hypothesis-tests`。
- 回归/ANCOVA/LSMean/EMMean 相关方法建议进入 `stats-linear-models` / `stats-linear-models-wasm`，共享设计矩阵、对比矩阵、协方差和 LSMean kernel。
- 生存分析、混合模型、复杂贝叶斯/模拟类方法优先独立，例如 `stats/survival-wasm`、`stats/mixed-models-wasm`，必要时走 native/server executor。
- wasm facade 使用统一入口 `execute_method_json(method_key, request_json)`，由 method key 决定实际 executor
- manifest 永远轻量常驻，executor 才懒加载

当前命名策略：

- crate 使用中性统计命名，例如 `stats-hypothesis-tests`，不使用 `tableout-*`，因为同一统计 executor 后续可能被 TableOut、FigureOut 或报告级自动解释共同调用。
- package 粒度按“依赖和体积”划分，不按单个统计函数划分。轻量假设检验先合入 `stats/hypothesis-tests`；重依赖模型放入 `stats/linear-models`、`stats/survival` 或 `stats/mixed-models`。
- method key 使用领域层级命名，例如 `ttest.one_sample`、`ttest.independent`、`ttest.paired`、`ttest.welch`。这个 key 是 DSL/IR 到 executor 的稳定桥梁。
- wasm 产物按 package lazy load。加载 `stats-hypothesis-tests-wasm` 后，可通过同一个 `execute_method_json` 路由多个 method key。
- DSL 内部项目不做自由别名兼容，必须使用 canonical method key。比如只接受 `ttest.paired`，不接受 `paired t-test` 或 `paired_t_test`。这样能减少 parser 和 executor plan 的歧义。

共享统计 kernel 的原则：

- 共享代码可以放进普通 Rust library crate，例如 `stats-kernel`、`stats-linear-algebra`、`stats-estimands`。
- 这些共享 crate 是源码依赖，会被各 wasm package 静态编译进去；浏览器端不依赖 Rust crate 级动态链接。
- 共享 crate 必须保持分层：轻量数值工具不要依赖重型模型求解器，避免一个通用包把所有 wasm 包都拖大。
- LSMean/EMMean 这类跨 ANCOVA、MMRM、线性模型都会用到的功能，应放在面向模型的共享 kernel，而不是放进 `stats/hypothesis-tests`。

## 前端插件加载流程

推荐流程：

```text
解析 DSL / block
  -> 从轻量 manifest registry 识别 method
  -> 生成 execution plan
  -> 判断缺失输入和参数
  -> 用户点击 run 或 preview 需要结果
  -> plugin-loader 根据 plugin key 加载 executor package
  -> executor 返回 ResultAtom bundle
  -> tableout-core / figureout-core 绑定到 Canonical IR
```

前端目录建议：

```text
apps/report-web/src/features/plugin-loader/
  registry/
    manifestRegistry.ts
    loadingHints.ts
  executors/
    loadSummaryExecutor.ts
    loadRegressionExecutor.ts
    loadSurvivalExecutor.ts
    loadMixedEffectsExecutor.ts
  state/
  errors/
```

`wasm-loader` 管 wasm package 初始化，`plugin-loader` 管 plugin executor 选择。

二者关系：

```text
plugin-loader
  -> asks wasm-loader to load the required wasm package
  -> calls plugin executor facade
  -> returns ResultAtom bundle
```

不要让 TableOut block editor 直接 import 某个统计 wasm。

## 执行位置策略

不是所有统计方法都必须在浏览器 wasm 里执行。

推荐保留三种执行位置：

```text
browser-wasm
  轻量、常用、数据量可控、需要即时交互

local/desktop native
  数据较大、依赖复杂、需要本地文件系统或多线程

server/compute worker
  长任务、受控环境、审计要求高、需要队列和权限
```

统一 plugin contract 必须屏蔽执行位置差异。

前端和 TableOut/FigureOut 只关心：

```text
PluginExecutionRequest
  -> PluginExecutionResult / ResultAtom bundle
```

不应关心这个结果来自 browser wasm、native sidecar 还是 server worker。

## ExecutionPlan 合同

`required_plugins: Vec<String>` 只能表达“需要什么”，不能表达“在哪里加载、调用哪个入口、输入输出角色是什么”。因此 canonical artifact 必须输出结构化执行计划。

当前合同：

```text
ExecutionPlan
  nodes[]
    node_id
    method_key
    scope               table / figure / report
    loading
      runtime_kind      manifest_only / wasm_package / native_sidecar / server_worker
      preferred_location
      package
      export_name
    input_roles
    output_fields
```

迁移原则：

- `required_plugins` 暂时保留为兼容字段，但前端执行应逐步改读 `execution_plan.nodes`。
- 有真实 executor 的 method 才能给出 `wasm_package` loading hint，例如 `ttest.* -> stats-hypothesis-tests`.
- 尚未实现 executor 的 method 使用 `manifest_only`，只用于 UI 解释和 diagnostics，不触发 lazy load。
- 前端 plugin-loader 应按 `node.loading.package` lazy load，而不是按硬编码 method 名 import wasm。

## 包体积决策建议

第一阶段建议：

- manifest / capability 常驻
- summary / simple comparison 可以内置
- ANCOVA / ANOVA 可以先合入 tableout executor
- Cox / survival、MMRM / mixed effects、复杂 regression 预留独立 executor

第二阶段建议：

- 按真实 bundle size 和使用频率拆包
- 对每个 plugin family 建 smoke fixture
- plugin package 加版本、hash、capability manifest
- 加载失败时允许 block 保持 plan/diagnostic，而不是整页失败
