# Shell Domain 与 Shape Reconciliation 设计

## 背景

当前系统已经把 `shell` 从“先出 final 再清空 value cell”调整成真正的 pre-execution 主线：

- `compile_shell`
- `render_shell_html`
- `execute_and_bind`
- `render_bound_table_html`

但这条主线要继续稳定下来，还缺三个关键对象：

1. `profile.variable_domains`
2. `compiler.axis_member_resolver`
3. `binding.shape_reconciliation`

如果没有这三层，`shell` 只能基于变量名和少量推断先出一个“格式壳”，却拿不到稳定的：

- categorical levels
- level labels
- level order
- planned members

最终就会出现两个问题：

1. `shell` 不够像正式结果
2. 执行后如果统计软件返回的 members 和 shell 推断不一致，系统没有正式对账层

## 核心结论

推荐采用下面这条主线：

1. `profile` 阶段生成正式的 `variable_domains`
2. `compile` 阶段由 `axis_member_resolver` 基于 DSL + domains 解析出 `planned members`
3. `compile_shell` 基于 `planned members` 生成 shell
4. `execute` 阶段拿到统计软件返回的 `actual members + values`
5. `shape_reconciliation` 对账 `planned members` 与 `actual members`
6. `binding` 基于 reconciliation 结果完成最终绑定

这里最重要的原则是：

- `planned members` 不是最终真理
- `actual members` 也不能直接覆盖一切
- 系统必须显式管理两者的差异

## 为什么不能直接用 `top_values`

当前 profile 中已经有：

- `variable_catalog.label`
- `variable_previews.sample_values`
- `variable_previews.top_values`

但 `top_values` 只能作为工作台预览信息，不能作为正式 shell/domain 合同。

原因如下：

### 1. 不完整

`top_values` 只保留高频前几项，不保证覆盖完整 levels。

### 2. 顺序不稳定

它通常按频数排序，但统计表需要的往往是：

- metadata 顺序
- code 顺序
- 业务顺序
- 首次出现顺序

### 3. 没有正式 level label

当前只有原始值频数，没有稳定的：

- `value`
- `label`
- `order`
- `source`

### 4. 无法表达未观察但合法的 levels

比如 treatment arm、visit、ordinal 等变量，经常存在：

- 当前数据子集里没出现
- 但表结构里仍应保留

### 5. 不适合审计和回放

`top_values` 是 profiling preview，不是正式语义对象。

## 新增对象一：`profile.variable_domains`

## 职责

`variable_domains` 是 profile 层输出的正式值域对象，负责稳定描述变量的可用成员。

它的职责不是“给用户看前几项值”，而是“给 compiler / shell / binding 提供正式 members 来源”。

## 建议结构

```ts
type VariableDomainProfile = {
  variable: string;
  domain_kind: "categorical" | "ordinal" | "binary";
  levels: CategoryLevelProfile[];
  source: "profiled_data" | "metadata_codelist" | "merged";
};
```

```ts
type CategoryLevelProfile = {
  value: string;
  label: string;
  order: number;
  observed_count?: number | null;
  is_missing: boolean;
  is_other: boolean;
};
```

## 设计原则

### 1. 与 `VariablePreview` 分责

- `VariablePreview`：给前端工作台看
- `VariableDomainProfile`：给系统编译链使用

### 2. 先支持最小来源

第一阶段可先基于数据直接生成：

- 全量 unique values
- 默认 `label = value`
- 默认 `order = observed order`

后续再接：

- metadata codelist
- code/decode
- level label override
- domain merge policy

这部分现在需要从“后续再接”提升为主线优先项。

原因是：

- `treatment`
- `visit`
- `population`

都已经进入 DSL authoring、shell 和 final binding 的关键路径。

如果这几个轴仍长期只依赖 observed levels，那么：

- shell 结构会随导入子集抖动
- visit 缺失 metadata-only levels
- population helper 会长期把正向值判断停留在 preview 猜测层

因此下一阶段推荐把 `variable_domains` 的默认语义改成：

- `levels` 默认表示 resolved merged domain
- `source = merged` 时必须能追溯 observed / metadata 两类证据

### 3. 关键分析轴优先治理

优先要能稳定承接：

- treatment
- visit
- population flag
- 常见 categorical row variables

## 新增对象二：`compiler.axis_member_resolver`

## 职责

`axis_member_resolver` 位于 compiler 层，负责把：

- `NormalizedSummaryIntent`
- `variable_domains`
- `dataset_semantic_profile`

解析成正式的 `planned members`。

这一步不直接生成 HTML，也不做统计计算。

它只负责回答：

- row axis 上有哪些成员
- column axis 上有哪些成员
- 每个成员的 value / label / order 是什么
- 哪些成员来自 metadata，哪些来自 observed domain

## 为什么需要单独一层

如果没有这一层，row/column 结构决策就会散落在：

- render
- execution
- binding

后面一定会出现：

- shell 一套推法
- final 一套推法
- 导出再来一套推法

这会直接破坏主线稳定性。

## 建议结构

```ts
type AxisMemberResolution = {
  row_members: AxisMember[];
  column_members: AxisMember[];
  diagnostics: AxisResolutionDiagnostic[];
};
```

```ts
type AxisMember = {
  axis: "row" | "column";
  variable?: string | null;
  value?: string | null;
  label: string;
  order: number;
  role: string;
  source: "dsl" | "domain" | "metadata" | "synthetic";
};
```

## 解析原则

### 1. `shell` 使用 planned members

`compile_shell` 必须消费这层，不再在 render 层零散猜 levels。

### 2. `final` 默认也以 planned members 为基准

执行和绑定要尽量复用这层，以保证 planned / final 结构尽可能一致。

### 3. 允许 planned 与 actual 不一致

这不应在 `axis_member_resolver` 内部解决，而应交给下一层 reconciliation。

## 新增对象三：`binding.shape_reconciliation`

## 职责

`shape_reconciliation` 位于 binding 层，负责对账：

- planned members
- actual members

它的目标不是强行证明两边一致，而是把差异正规化。

## 为什么必须有这层

现实里 shell 和结果不一致是正常现象，主要原因包括：

1. profile 推断 levels 不完整
2. 统计软件默认排序不同
3. label/value 映射不同
4. 某些 levels 被统计软件自动折叠或省略
5. compare/stat bundle 结构变化
6. 过滤后子集 members 发生变化

如果没有正式 reconciliation 层，系统只能：

- 静默错绑
- 直接失败
- 或把脏逻辑散在 render/binding 里

## 建议结构

```ts
type ShapeReconciliation = {
  status: "exact" | "compatible" | "conflict";
  row_diff: MemberDiff[];
  column_diff: MemberDiff[];
  diagnostics: ReconciliationDiagnostic[];
};
```

```ts
type MemberDiff = {
  kind:
    | "exact_match"
    | "reordered"
    | "relabeled"
    | "missing_in_actual"
    | "extra_in_actual"
    | "incompatible";
  planned_label?: string | null;
  actual_label?: string | null;
  planned_value?: string | null;
  actual_value?: string | null;
};
```

## 处理原则

### 1. 排序不同

- 视为 `compatible`
- 可自动重排
- 输出 warning

### 2. value 相同、label 不同

- 视为 `compatible`
- 优先保留 actual label
- 输出 warning

### 3. planned 有、actual 没有

- 如果属于空子集或零计数，可保留 shell member 并显示空结果
- 否则 warning

### 4. actual 多出 planned 没有的 member

- 视为高优先级 warning
- 可追加显示或进入 diff 诊断

### 5. shape 本身冲突

- 视为 `conflict`
- 阻断自动绑定或要求人工确认

## 推荐总流程

建议把系统主线明确成下面这样：

```text
profile_dataset
  -> variable_domains

compile_dsl
  -> normalized intent

axis_member_resolver
  -> planned members

compile_shell
  -> shell spec / layout graph

stat execution
  -> actual members + values

shape_reconciliation
  -> diff / diagnostics / mapping

result binding
  -> bound table

render_shell_html / render_bound_table_html
```

## 为什么这比“shell 和 final 完全独立”更好

如果 shell 和 final 各推各的：

- shell 只是示意图
- final 才是真表
- 两者之间没有正式映射

短期看似省事，长期会带来：

- binding 逻辑更脏
- provenance 更难解释
- 导出更难统一
- 用户也无法知道 shell 为什么和结果不同

因此更科学的方式是：

- shell 是 `planned layout`
- final 是 `actual layout + values`
- reconciliation 是两者之间的桥

## 最小代码改造清单

下面按最小可落地顺序列出代码改造清单。

## Phase 1：在 profile 中增加正式 domain

### 目标

让系统不再依赖 `top_values` 作为 shell members 来源。

### 改造点

1. 在 [profiling/mod.rs](/Users/hk/SyncuRepo/TableOut0405/crates/core/src/profiling/mod.rs) 中新增：
   - `VariableDomainProfile`
   - `CategoryLevelProfile`
2. 在 `ProfilePayload` 中新增：
   - `variable_domains: BTreeMap<String, VariableDomainProfile>`
3. profiling 时对 `Categorical / Binary / Ordinal` 变量生成完整 levels
4. 第一阶段先采用：
   - `label = value`
   - `order = observed order`
   - `source = profiled_data`

## Phase 1.5：把 domain 升级为 merged contract

### 目标

让 `variable_domains` 从“profiled observed levels”升级成“resolved merged domain”。

### 改造点

1. `profiling` 读取 metadata codelist 或等价术语源
2. 对 `treatment / visit / population` 优先执行 domain merge
3. `VariableDomainProfile.levels` 改为对外正式消费的 resolved levels
4. 同时保留：
   - `observed_levels`
   - `metadata_levels`
   - `merge_notes`
5. 编译链默认消费 resolved levels，而不是临时在 compiler 中再拼 metadata

## Phase 2：在 compiler 中增加 axis member resolver

### 目标

把 row/column members 解析从 render 层抽出来。

### 改造点

1. 新增文件：
   - `crates/core/src/compiler/axis_member_resolver.rs`
2. 定义：
   - `AxisMember`
   - `AxisMemberResolution`
3. `compile_shell` 调整为：
   - 先 `resolve_axis_members`
   - 再根据 resolution 生成 shell layout
4. `row_axis_spec / column_axis_spec` 的展开逻辑迁移到 resolver

## Phase 3：在 binding 中增加 shape reconciliation

### 目标

让 planned 与 actual 的差异变成正式对象，而不是散在绑定逻辑里。

### 改造点

1. 新增文件：
   - `crates/core/src/binding/shape_reconciliation.rs`
2. 定义：
   - `ShapeReconciliation`
   - `MemberDiff`
   - `ReconciliationDiagnostic`
3. `execute_and_bind` 调整为：
   - 先拿 actual members
   - 再 reconcile
   - 最后按映射绑定 values

## Phase 4：把 diagnostics 接到前端

### 目标

让用户知道 shell 和 final 为何不同。

### 改造点

1. `RenderHtmlResponse` 或 binding 输出中增加 reconciliation diagnostics
2. workbench preview 区展示：
   - missing members
   - extra members
   - reordered members
   - relabeled members

## 最小实施建议

为了兼顾序贯推进和主线稳定，建议严格按下面顺序做：

1. 先补 `profile.variable_domains`
2. 再做 `compiler.axis_member_resolver`
3. 再做 `binding.shape_reconciliation`
4. 最后把差异 diagnostics 接到前端

不要反过来先做 reconciliation。

因为如果前面没有稳定的 `planned members`，后面的 reconciliation 也无从成立。

## 当前实现状态

当前代码已经落下第一版最小实现：

1. `profile` 正式输出 `variable_domains`
2. `CompileDslRequest` 已携带 `variable_domains`
3. `compiler.axis_member_resolver` 已存在并接入 `compile_shell`
4. `shell` 生成时已经优先消费 planned members，而不是继续直接猜分类 levels
5. `final` 路径已改为先拿同一份 `AxisMemberResolution`，再展开列轴和分类 levels
6. 当 formal domain 存在时，`final` 不再直接从观测行临时推 `levels`
7. 只有 formal domain 缺失时，`final` 才回退到 observed values，避免整张表无法出数
8. `final` 路径仍会对账 planned members 与 actual members，并把差异写入 render diagnostics
9. 前端 preview 面板已经可以看到这批 render diagnostics
10. `ResultBindingSpec` 已显式承接 `planned_members / actual_members / reconciliation`
11. `CompileDslResponse` 已显式增加 `summary_contracts`，由 compiler 直接产出 `intent + resolved members`
12. export adapter 与 plugin executor 的占位接口已改成必须直接消费 `summary_contracts`

当前仍属于第一版：

- `row_axis_spec / column_axis_spec` 仍是“声明式 spec”，稳定 members 由 resolver 统一展开
- `variable_domains` 主要已覆盖 profiled data，并对关键语义轴接入 metadata merge
- `level label` 先默认等于 `value`
- `shape_reconciliation` 目前是最小 diff 分类，还没有做复杂自动映射
- 前端目前先显示 diagnostics 文本，还没有独立差异面板

这意味着目前已经完成了两件关键收口：

- shell 可以消费正式分类值域
- final binding 已显式复用同一份 resolved members，并把它收进 binding 合同

这样主线已经进一步收口到 compiler 正式输出层。

当前下一步优先级最高的是把还未展开的真实执行器实现，也统一挂到 `summary_contracts` 上，而不是继续从 `CompileDslResponse.normalized_summaries` 临时补 resolver。

比起先做复杂 reconciliation 或独立差异面板，更值得先把：

- `summary_contracts` 在真实执行器中的全面落地

从“接口已统一”升级成“真实实现也全部直接消费”。

因为现在虽然 compiler 已经直接产出这份合同，但如果下游还不统一消费它：

- 不同执行器仍可能回退到各自的 intent/axis 组装逻辑
- 后续插件执行器或多格式导出难以复用同一份 axis members
- `row_axis_spec / column_axis_spec -> resolved members -> summary_contracts -> final binding` 这条主线还没有在所有下游形成单一对象流

## 最终建议

最适合迁移到当前系统上的策略是：

- `profile` 负责提供正式值域
- `compiler` 负责生成 planned members
- `binding` 负责对账 planned / actual
- `render` 只负责投影

在当前阶段，这里还应补一条更具体的执行建议：

- 先把 `compiler` 输出升级为“intent + resolved members”一起下传
- 再让 shell / binding / export / plugin executor 全部直接消费这份 compiler 合同
- 然后把真实 export / plugin 执行逻辑逐步替换掉当前占位实现
- 最后继续加深 `shape_reconciliation` 的自动映射能力

这样 shell 不会退化成示意图，final 也不会成为另一套平行结构。
