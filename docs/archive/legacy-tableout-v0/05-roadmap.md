# 第一版实施路线图

## 目标

这份文档定义 DSL-first 架构下的第一版实施顺序。

排序原则不是“哪一块最容易先做出界面”，而是“哪一层先稳定，后面的层才不会返工”。

## 总体顺序

### Phase 0：先冻结 DSL 与核心合同

先完成：

- `summary DSL`
- `lexical rules`
- `summary AST`
- `normalized intent`
- `output contract`
- `cell provenance`
- `audit package`
- `policy orchestration contract`

这一步只求合同稳定，不求 UI 完整。

### Phase 1：打通 summary 主链

完成：

- `summary <vars> by <group>` 解析
- `stats` / `compare` 语句解析
- 默认规则补全
- 轻量 policy binding / resolve
- summary 执行计划生成
- HTML + provenance 输出

这一阶段的目标是让一份极简 DSL 可以稳定出一张 summary 表。

### Phase 2：建设薄前端工作台

完成：

- DSL editor
- diagnostics panel
- HTML preview container
- cell provenance drawer

这一阶段不做前端统计推断，只做后端结果承载。

### Phase 3：稳固后端渲染与 provenance

完成：

- `RenderedHtmlTable` 正式合同
- `cell_id -> provenance` 稳定映射
- 审计包接入 DSL 语句引用
- 默认值来源记录

### Phase 4：扩 summary 能力与简单比较

完成：

- 连续型 / 分类型默认规则稳定化
- `compare method=auto`
- 更多 summary 布局与脚注能力

### Phase 5：扩到 contrast / model

当前主线稳定后，再扩：

- contrast DSL
- model DSL
- 完整 estimand / missing / sensitivity orchestration
- 对应执行计划与输出合同

## 第一版硬约束

1. 不允许把计算逻辑回填到前端
2. 不允许让 DSL 和 UI 表单各维护一套语义
3. 不允许让 HTML 表结构依赖前端二次拼装
4. 不允许 provenance 由前端临时状态补齐
5. 不允许在 summary 主链未闭环前过早扩 contrast / model 细节

## 当前阶段的最小验收标准

- 用户输入 `summary AGE+SEX by TRT01A`
- 后端完成解析、补全、执行和绑定
- 返回 HTML table 与 provenance index
- 前端只通过 HTML + provenance 完成展示与点击查看

## 下一步建议

为了兼顾序贯推进和主线稳定，建议下一步直接做下面四件事：

1. 优先把 `profile.variable_domains` 升级成 `observed + metadata merged`，先覆盖 `treatment / visit / population`
2. 让 `StoredProfile / ProfilePayload` 显式承接 domain evidence，而不再只是 profiling snapshot
3. 在此基础上再继续深化 `shape_reconciliation` 的自动映射能力
4. 最后再把前端 diagnostics 文本升级成独立差异面板
