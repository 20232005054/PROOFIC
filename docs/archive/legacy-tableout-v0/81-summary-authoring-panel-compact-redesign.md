# Summary Authoring 紧凑化重构说明

## 1. 背景

`Summary Authoring` 当前既要承接 `summary + simple comparison`，又不能越界长成第二套 `contrast`。

这次调整的目标不是把它做成完整算法面板，而是把用户最常用、最基础的 authoring 动作收拢成一个紧凑 block：

- method 默认走 `auto`
- 支持直接补充 `Analysis Variables`
- 支持直接选择 `Group Variable`
- 支持按连续型 / 分类变量 / 统计结果分区选择 `Report Items`
- 支持对分析变量与报告项排序

## 2. 产品取舍

## 2.1 Method 是否还要暴露

保留，但默认值与推荐值都应是 `auto`。

原因：

- 从行业使用习惯看，baseline table / demography / disposition 这类 summary 表，大多数用户首先要的是“快速得到合理的简单比较”，不是先选算法名。
- 从架构边界看，`summary` 应优先承接 `simple comparison`，而不是显式算法 authoring。
- 但当前系统已经有 capability 驱动的 `method -> report/input` 联动链路，完全去掉 method 会切断已有能力描述与后续扩展点。

因此这次采用：

- UI 上把 `auto` 明确标成默认主路径
- 其它 method 继续保留为 override，而不是主入口

## 2.2 Analysis Variables / Group Variable 是否重复

允许重复入口，但状态只能有一份。

也就是说：

- 变量管理里的“分析 / 分组”按钮继续保留
- `Summary Authoring` 中再提供一次 Analysis / Group 的直接入口
- 两边都回写同一份 DSL，不维护各自独立表单状态

这样做的好处是：

- 用户在变量浏览时可以快速写入
- 用户在 summary 配置时也能集中调整
- 不会出现两个入口改出两套不一致状态

## 2.3 是否支持两个嵌套的 Group Variable

当前不支持，且不建议在这次先做。

原因有两层：

1. 行业层面
   - `summary` 的最常见需求仍是单层 treatment/arm/group 展示。
   - 二级分组通常会迅速引入更复杂的表壳、总计规则、跨层比较语义，用户心智已经接近“结构化 table layout”或“contrast request”。

2. 架构层面
   - 当前 `summary` 主句与 authoring snapshot 只承接单个 `by`
   - 渲染层、binding、以及很多 helper 都默认只有一个 group 轴来源
   - 如果前端先做“双 group” UI，而 DSL / compiler / render 仍是单 group，就会形成假能力

所以本次策略是：

- `Summary Authoring` 只支持一级 `Group Variable`
- 在文案中明确说明二级嵌套是后续 grammar / layout 级能力，不在这层偷跑

## 3. 交互设计

## 3.1 Analysis Variables

- 增加一个紧凑的候选下拉
- 支持加入当前 summary block
- 已选变量支持拖拽排序
- 已选变量支持移除

排序后直接回写 `summary A+B+C ...` 主句顺序。

## 3.2 Group Variable

- 增加单选下拉
- 支持切换到某个分组变量
- 支持清空为 `Overall / No Group`

清空时回写为无 `by` 的 summary 主句。

## 3.3 Report Items

按三类分区：

- 连续型变量
- 分类变量
- 统计结果

交互规则：

- 先通过勾选决定是否纳入
- 已选条目在上方单独展示
- 已选条目支持拖拽排序
- 排序顺序就是最终 report item 写回顺序

并且在 UI 中明确区分：

- 复合项：合并一列显示
- 原子项：各自独立占列

这样可以避免把 `lsmean_ci` 和 `lsmean + ci`、或未来的 `mean_ci` 和 `mean + ci` 混为一谈。

## 4. 这次实现的后端配套

为了让前端的“选择 + 排序”不是假动作，这次同时补了两个 authoring mutation：

- `set_summary_variables`
  - 用于整体回写 summary 主句中的分析变量顺序
- `set_summary_group_by`
  - 扩展为支持清空已有 `by`

这两个能力都属于 authoring mutation 层，不涉及 DSL grammar 语义扩展。

## 5. 边界结论

这次重构后的 `Summary Authoring` 应保持以下定位：

- 它是 `simple comparison` 的紧凑配置面板
- 它不是完整算法面板
- 它允许多入口，但不允许多状态源
- 它允许单层 group，不在当前阶段承接嵌套 group
- 它允许 report 组合与顺序控制，但不把 summary 推向完整 contrast request
