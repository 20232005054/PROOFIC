# 算法 DSL、Plugin 执行与前端交互一体化蓝图

> 注：这份蓝图当前主要适用于后续 `contrast / model` 主线。`summary` 已在 v0.3 草案中收回到“内置简单 compare”，不再作为算法 authoring 的主要承载层。

## 目标

这份文档在 `DSL v0.3` 草案基础上，进一步冻结整条算法主线的协作方式：

- 用户如何在 DSL 中声明算法
- 前端如何帮助用户调整算法并把修改回写 DSL
- plugin capability 如何为 UI 提供候选参数与可报告输出
- plugin executor 如何把 DSL/intent 翻译成统一执行计划
- binding、render、export 如何稳定消费算法结果

这份蓝图的重点不是某一个插件，而是保证未来 `contrast / model / ancova / regression / logistic / cox / mmrm / 更复杂模型` 都能放进同一条架构主线。

## 主线结论

系统应固定下面这条闭环：

```text
Profile / Metadata
  -> DSL Authoring
  -> AST / Normalize Intent
  -> Compiler Summary or Model Contract
  -> Plugin Capability
  -> UI 编辑与 DSL 回写
  -> Plugin Execution Plan
  -> Result Binding Contract
  -> Layout / Render / Export Projection
```

其中四条约束必须长期保持：

1. `DSL` 是唯一执行真源
2. `plugin` 是内部实现，用户语言只写统计方法
3. `report` 先决定默认报几列，projection 决定列内怎么显示
4. 任何会改变统计结果的 UI 修改都必须回写 DSL

## 一、用户体验主线

### 1. 默认作者体验

用户首先只需要写极简 DSL：

```text
contrast CHG by TRT01A
  use ADLB
  method ancova
end
```

这个层级适合：

- AI 快速生成初稿
- 用户快速搭建表骨架
- 常规场景直接使用默认算法参数

### 2. 展开算法面板后的体验

当前端识别到 `method ancova` 后，读取 capability，展示：

- 可选协变量列表
- 可选输出字段或模板
- 该方法支持的少量高价值参数

更准确地说，这里不应是“写死 ANCOVA 面板”，而应是：

- capability 有 `input_controls`
  - 前端按角色渲染输入区
- capability 有 `parameter_controls`
  - 前端按参数元数据渲染参数区
- capability 有 `report_items`
  - 前端按 report item 渲染输出区

这样后续接：

- `ancova`
- `logistic`
- `cox`
- `mmrm`

时，前端只是在消费不同 capability，而不是复制不同面板。

例如：

- `adjust BASE, REGION`
- `report estimate_ci, p_value`

用户一旦勾选或取消这些项，前端立即把 DSL 更新为：

```text
contrast CHG by TRT01A
  use ADLB
  method ancova
  adjust BASE, REGION
  report estimate_ci, p_value
end
```

### 3. 高级参数体验

对于 `MMRM / logistic / cox` 这类复杂方法，前端高级面板也仍然遵循同一原则：

- 先由 capability 告诉前端可调项
- 用户编辑
- 修改结果回写 DSL

只是第一阶段先不把全部复杂参数都放进 parser。

## 二、DSL 层原则

### 1. 用户语言写方法，不写 plugin

正确方向：

```text
method ancova
method mmrm
method logistic
```

不建议：

```text
plugin mixed_effects
plugin logistic_regression
```

原因：

- 方法名是稳定的业务语言
- plugin 名只是内部路由实现
- 后续插件替换不应影响 DSL 和审计

### 2. 当前冻结的最小算法语句

当前建议优先冻结在 `contrast DSL`：

- `method`
- `adjust`
- `report`

它们分别负责：

- `method`: 声明方法家族
- `adjust`: 声明协变量/调整变量
- `report`: 声明结果字段或高层报告模板

### 3. 后续扩展语句

后续推荐扩展到 `model DSL` 的高价值语句：

- `subject`
- `time`
- `effect`
- `covariance`
- `ddfm`
- `link`

但第一阶段 parser 不一次性全做完。

## 三、Intent 与 Compiler Contract

当前算法 authoring 主线应显式承接：

- `method_binding`
- `adjustment`
- `report_spec`

这三个字段的意义分别是：

- `method_binding`
  声明 summary/model 当前选用的方法
- `adjustment`
  保存协变量列表
- `report_spec`
  保存想报告的字段或模板

对于 `contrast / model`，compiler 不应重新发明这些算法语义，而应把它们和结构合同一起向下游传递。

## 四、Plugin Capability 的职责

即使 DSL 是唯一真源，capability 仍然必须存在。

因为前端需要知道：

- 该方法支持哪些输入角色
- 某个角色是否必填
- 候选变量从哪一类变量池里来
- 支持哪些可调参数
- 支持哪些输出字段/模板
- 哪些组合合法，哪些不合法

### 推荐最小 capability 结构

- `method_name`
- `family`
- `supported_block_kinds`
- `input_controls`
- `parameter_controls`
- `output_capabilities`
- `projection_templates`
- `constraints`

当前前端最小落地建议是：

- `covariate`
  - 直接接到 `adjust`
- `report_items`
  - 直接接到 `report`
- `subject / time / covariance / ddfm`
  - 先作为 capability 驱动的识别槽位显示
  - 等 DSL 正式加语句后再接通回写

### 例子：ANCOVA capability

- `method_name = ancova`
- `input_controls`
  - response variable: 单选，必填，continuous
  - group variable: 单选，可从主句 `by` 默认带入
  - covariates: 多选，可选，continuous/categorical
- `output_capabilities`
  - `estimate`
  - `ci_lower`
  - `ci_upper`
  - `p_value`
  - `estimate_ci`
- `parameter_controls`
  - 第一阶段可以为空或只留 `confidence_level`

### 例子：MMRM capability

- `method_name = mmrm`
- `input_controls`
  - response variable
  - subject variable
  - time variable
  - covariates
- `parameter_controls`
  - `covariance`
  - `ddfm`
- `output_capabilities`
  - `lsmean`
  - `ci_lower`
  - `ci_upper`
  - `p_value`
  - `lsmean_ci`

## 五、前端交互与 DSL 回写

前端不应该持有一份脱离 DSL 的“最终执行配置”。

正确流程应是：

1. 读取 DSL
2. normalize 后得到 method/adjust/report
3. 根据 method 拉取 capability
4. 用 capability 渲染算法面板
5. 用户修改算法设置
6. 前端把修改同步回 DSL
7. 再重新 compile / render

### 推荐的 UI 分层

#### 第一层：主句编辑

- 变量
- 分组变量
- 数据集
- where/population/visit

#### 第二层：方法编辑

- `method`
- `adjust`
- `report`

#### 第三层：高级参数编辑

- `subject`
- `time`
- `covariance`
- `ddfm`
- `link`

第三层允许延后上线，但架构上必须预留。

## 六、Plugin Executor 的职责

plugin executor 不应该再自行猜表结构，也不应该自己维护另一套算法配置。

它应该统一消费：

- `contrast_contract / model_contract`
- `binding_contract`
- `method_binding`
- `adjustment`
- `report_spec`

再生成标准化的：

- `PluginExecutionPlan.inputs`
- `PluginExecutionPlan.outputs`
- `PluginExecutionPlan.diagnostics`

### 当前执行计划层至少要表达

- 方法
- response / analysis / group / covariate 等输入角色
- planned rows / columns
- 动态 term / contrast / scenario 维度
- estimate / ci / pvalue / lsmean 等输出字段

## 七、report 与 projection 的关系

这是整条主线里最容易混淆的点，必须单独冻结。

### `report` 的职责

`report` 只负责声明：

- 默认要几个结果 slot
- 每个 slot 装哪些统计字段

例如：

```text
report estimate_ci, p_value
```

它表达的是：

- 第 1 个 slot: `estimate + ci_lower + ci_upper`
- 第 2 个 slot: `p_value`

而：

```text
report estimate, ci, p_value
```

表达的是：

- 第 1 个 slot: `estimate`
- 第 2 个 slot: `ci_lower + ci_upper`
- 第 3 个 slot: `p_value`

因此 `estimate_ci` 与 `estimate, ci` 不是一回事，它们对应的默认列结构不同。

### projection 的职责

projection 负责决定这些 slot 如何显示成最终表：

- slot 内是 `1.23 (0.80, 1.65)` 还是 `1.23 [0.80, 1.65]`
- 列头写 `Estimate (95% CI)` 还是 `Estimate / CI`
- 是否在 cell 内附带格式规则、脚注标识、精度控制

所以：

- `report` 决定“默认几列、每列装什么”
- projection 决定“每列内部怎么显示”

### 为什么不能混在一起

如果把两者混成一条 DSL 语句，会出现：

- 同一份统计结果无法被不同导出格式复用
- render/export 为了版式重新解释算法语义
- DSL 很快变成布局脚本

这会直接破坏现有主线。

## 八、后续 `model DSL` 的建议方向

当前 `summary` 仍然是描述统计 authoring 主入口，但算法 authoring 主线应逐步转向 `contrast`，更复杂模型再进入独立 `model` block。

示例方向：

```text
model AVAL by TRT01A
  use ADLB
  method mmrm
  subject USUBJID
  time AVISIT
  adjust BASE
  report lsmean_ci, p_value
end
```

这个方向比直接把 summary 扩成完整建模语法更稳，因为：

- summary 语义不会被拖乱
- model 的复杂输入角色有单独归属
- UI 和 plugin capability 也更容易按 block kind 区分

## 九、实施顺序建议

### 第一阶段

- 冻结 `method / adjust / report`
- 打通 AST / parser / normalize
- plugin executor 直接消费这三项
- 文档明确 `report` 与 projection 的边界

### 第二阶段

- 定义 capability descriptor 正式合同
- 前端做算法面板的 capability 读取
- 修改面板回写 DSL

### 第三阶段

- 扩 `subject / time / covariance / ddfm / link`
- 建立 `model DSL`
- 把复杂模型插件纳入同一执行计划层

## 十、下一步开发主线

当前最值得继续推进的是：

1. 在代码里补 `PluginCapabilityDescriptor` 的正式结构
2. 让前端能读取某个 `method` 的 capability 草案
3. 让 `report` 直接控制默认 projection slot，再单独定义 slot 内格式模板
4. 再扩 `subject / time / covariance / ddfm / link`

这样推进能同时兼顾：

- 当前 summary 主线不断裂
- 后续复杂模型不返工
- UI 和 DSL 始终共用一份执行真源
