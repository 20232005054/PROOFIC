# Plugin Capability、DSL 与前端交互一体化设计

> 注：当前这份设计主要面向后续 `contrast / model` 的算法 authoring。`summary` 已收回到内置简单 compare，不再作为 capability 驱动算法配置的主承载层。

## 目标

这份文档回答四个问题：

1. contrast/model DSL 如何承接算法选择与算法修改
2. plugin executor 如何消费这些算法配置
3. 前端如何展示并编辑算法能力
4. export/render 如何把结果字段投影成列标签和单元格格式

## 主线结论

当前系统应固定下面这条主线：

```text
Profile / Metadata
  -> DSL Authoring
  -> Normalize Intent
  -> Compiler Summary Contract
  -> Plugin Capability
  -> Plugin Configuration
  -> Plugin Execution Plan
  -> Binding Contract
  -> Layout / Render / Export
```

其中最重要的约束是：

- DSL 是唯一执行真源
- UI 上所有影响结果的算法修改都必须回写 contrast/model DSL
- plugin capability 负责“告诉前端能改什么”
- plugin executor 负责“把 DSL 与 contracts 翻译成统一执行计划”

## 一、DSL、UI、plugin 的职责边界

### DSL

DSL 负责：

- 声明主分析意图
- 声明统计方法
- 声明协变量
- 声明报告字段或报告模板

DSL 不直接写内部 plugin 名。

这里当前主要指后续的 `contrast` 与 `model`。

### 前端 UI

前端 UI 负责：

- 读取 plugin capability
- 展示候选变量、可调参数、可输出字段
- 帮助用户编辑算法配置
- 把修改后的结果写回 DSL

前端 UI 不保存独立于 DSL 的“执行真相”。

### plugin executor

plugin executor 负责：

- 根据 DSL/intent 决定方法家族
- 根据 capability 校验配置是否允许
- 结合 `contrast/model contract + binding_contract` 生成统一执行计划

## 二、为什么 capability 仍然必须存在

即使 DSL 最终承接所有修改，capability 仍然必不可少。

因为前端需要知道：

- 哪些变量角色可以选
- 哪些参数可以改
- 这些参数的候选值是什么
- 哪些输出字段可以报告
- 当前 block kind / method family 下哪些组合合法

所以 capability 的职责是：

- 给 UI 提供结构化能力视图
- 给 compiler/executor 提供合法性边界

而不是替代 DSL 存储最终配置。

## 三、前端交互建议

### 第一层：DSL 默认极简

默认用户只看到：

- 主句
- 常规 `stats`
- 简单 `method`

### 第二层：算法配置面板

当用户展开“算法设置”时，前端读取 capability，展示：

- 可选协变量
- 可选 subject/time 变量
- 可选输出字段/模板
- 少量高价值算法参数

这里应尽量由 capability 元数据驱动，而不是为每个方法单独写 UI：

- capability 声明了 `covariate`
  - 前端才显示协变量区
- capability 声明了 `subject_variable`
  - 前端才显示 subject 槽位
- capability 声明了 `time_variable`
  - 前端才显示 time 槽位
- capability 声明了 `parameter_controls`
  - 前端才显示参数区

当前最小落地可以分两层：

- DSL 已有正式语句承接的能力
  - 直接允许编辑并回写 DSL
- capability 已暴露、但 DSL 语句尚未正式承接的能力
  - 先展示为“已识别能力 / 待接通语法”的槽位

### 第三层：修改即回写 DSL

当用户修改配置后，前端不只更新内存状态，而是同步改写 DSL。

## 四、Plugin Capability 的最小结构

建议至少包含：

- `method_name`
- `family`
- `supported_block_kinds`
- `input_controls`
- `parameter_controls`
- `output_capabilities`
- `default_projection_templates`
- `constraints`

### `input_controls`

回答：

- 能选哪些输入角色
- 来源变量池是什么
- 单选/多选
- 是否必填

前端应直接用 `allowed_variable_kinds` 去 profile variable catalog 里过滤候选变量，而不是本地写死某个方法能选哪些变量。

### `parameter_controls`

回答：

- 哪些参数允许调
- 类型是什么
- 候选值是什么
- 默认值是什么

即使当前某些参数还不能回写 DSL，这层能力元数据也应先建好。这样后续接 `covariance / ddfm` 时，不需要重做前端面板结构。

### `output_capabilities`

回答：

- 能输出哪些字段
- 支持哪些模板组合

## 五、report 与 projection template 的关系

必须明确：

- `report` 先决定默认的 projection slot 结构
- projection template 再决定 slot 内部显示形式

例如：

```text
report estimate_ci, p_value
```

表示需要：

- 第 1 个 slot: `estimate + ci_lower + ci_upper`
- 第 2 个 slot: `p_value`

而：

```text
report estimate, ci, p_value
```

表示需要：

- 第 1 个 slot: `estimate`
- 第 2 个 slot: `ci_lower + ci_upper`
- 第 3 个 slot: `p_value`

但最终可以投影成：

- `Estimate | 95% CI | P-value`

也可以投影成：

- `Estimate (95% CI) | P-value`

也就是说，`report` 本身已经决定了默认列数和列组装边界，projection template 只负责每列内部的格式化方案。

## 六、plugin executor 如何消费这些对象

当前执行器应统一消费：

- `summary_contract`
- `binding_contract`
- `method_binding`
- `adjustment`
- `report_spec`

然后生成：

- `PluginExecutionPlan.inputs`
- `PluginExecutionPlan.outputs`

其中 `PluginExecutionPlan.outputs[*].projection_slots` 应直接表达：

- 每个 `report item` 对应哪个 slot
- slot 包含哪些统计字段
- slot 默认是单值 cell 还是复合文本 cell

## 七、当前建议的推进顺序

1. 先冻结 `method / adjust / report`
2. 让 normalize intent 显式承接这三类字段
3. 让 plugin executor 直接消费这些 intent 字段
4. 定义 capability descriptor 的正式接口
5. 前端先做“可读能力面板”
6. 再做“编辑并回写 DSL”的算法面板
7. 最后再扩到 `covariance / ddfm / link / subject / time`
