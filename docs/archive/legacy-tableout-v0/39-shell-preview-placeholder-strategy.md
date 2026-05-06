# Shell Preview 策略

## 背景

当前主线已经明确是：

`DSL -> compile -> render_html -> wasm -> web preview`

这条链路有两个关键约束：

1. 前端不是统计引擎
2. HTML preview 的语义唯一来源是后端

因此，如果要支持“先出 shell，再出完整 table”，核心问题不是界面能不能摆两个 preview，而是：

- shell 是否被建模成正式后端对象
- DSL 是否需要显式声明这种状态

## 结论

这个方向可行，而且不必打破现有流程。

但前提是：

- `shell preview`
- `final table preview`

都必须被定义为同一条后端渲染主线上的不同输出状态，而不是前端在现有 HTML 上私自填 `XX`。

换句话说，推荐方案不是“前端补占位”，而是“后端先产出 shell / final 两种正式 preview”。

## 为什么前端直接填 `XX` 不合适

如果由前端在已有 HTML 上临时插入占位符，会直接削弱当前已经冻结的几条原则：

### 1. 打破 backend-owned rendering

当前 preview 的正式语义来自 `render_html`。

如果前端自己决定哪些 cell 要填 `XX`、哪些保留空白，就等于前端开始拥有一套独立的表意规则。

### 2. provenance 会失真

当前点击 cell 的 inspector 元数据来自后端输出的 `data-*` 和 `provenance_index`。

如果 `XX` 是前端补的：

- 这个值没有正式 provenance
- 也没有明确 result key
- 用户无法区分“这是预期占位”还是“真实统计结果”

### 3. 导出链路会分叉

将来 HTML、RTF、XLSX、DOCX 都应复用同一套布局语义。

如果占位逻辑只存在于前端 DOM：

- Web preview 能看见
- 其他格式没有同等状态
- 同一张表在不同出口下表现不一致

### 4. 后续 mock data / sample data 路线会更难收敛

你提到未来可能先喂一段 mock 数据或示例数据，再切回完整数据。

这本质上已经不是“前端把空格替换成 XX”，而是“系统要支持多种 preview data mode”。

这类语义应该落在编译/渲染合同里，而不是落在前端显示层。

## 推荐建模

推荐把 preview 明确拆成两种状态，但仍走同一套后端输出合同。

### 1. Shell

只表达结构：

- 标题
- stub/column header
- row/column 布局
- footnote anchor
- 空 value cell

这个状态适合 TLG shell。

### 2. Final

表达最终结果：

- 使用真实统计结果
- 保留完整 provenance
- 作为正式导出和审计来源

## 当前实现状态

目前代码已经补上两件最小骨架：

1. `render_html` 请求/响应显式带 `preview_mode`
2. `shell` 已经改成 pre-execution 主线，不再依赖“先算 final 再清空 cell”
3. 前端 workbench 可以切换 `shell / final`

当前这一步仍是最小实现：

- `shell` 会先编译结构壳，并按已知统计格式填入 `XX` / `XX.X` / `XX (XX.X%)` 一类规划占位
- `final` 继续显示真实结果

当前 `contrast` 也已接入同一原则，但占位由 `projection slot` 驱动，而不是复用 `summary` 的统计 bundle：

- `estimate / difference / ratio / test_statistic / margin`
  -> `XX.X`
- `ci / ci95`
  -> `[XX.X, XX.X]`
- `p_value`
  -> `0.XXXX`
- `method`
  -> `XXX`
- `decision`
  -> `Pending`

布局、HTML 容器和 provenance 主链保持同源。

## 推荐合同

### 核心思路

不要新增一条平行 preview 工作流。

应该把现有 `RenderHtmlResponse` 提升成“带渲染状态”的正式对象。

建议新增：

```ts
type PreviewRenderMode = "shell" | "final";
```

```ts
type RenderHtmlRequest = {
  compile_request: CompileDslRequest;
  dataset_semantic_profile: DatasetSemanticProfile;
  csv_text?: string | null;
  preview_mode?: PreviewRenderMode | null;
};
```

```ts
type RenderHtmlResponse = {
  html: string;
  diagnostics: string[];
  layout_graph: TableLayoutGraph;
  provenance_index: ProvenanceIndex;
  preview_mode: PreviewRenderMode;
};
```

## 是否需要 DSL 扩语句

结论是第一阶段不建议先加 DSL 语句。

### 为什么第一阶段不建议加

`shell / final` 更像“渲染模式”或“执行环境模式”，而不是分析语义本身。

分析语义仍然是：

- 分析谁
- 怎么分组
- 统计什么
- 用什么过滤

而不是“这张表现在想用什么显示态”。

把显示态直接写进 DSL，容易把 authoring DSL 和 runtime preview mode 混在一起。

第一阶段更稳的做法是：

- DSL 保持描述分析意图
- `render_html` 请求参数决定当前产出 shell / final

如果将来真的要做 mock/example data 预览，再把它提升为 DSL 或模板层配置更合适。

## UI 设计建议

你提到“shell 的 html preview 和 table preview 上下并列展示”，这个方向是可行的。

但建议做成“同源双视图”，不要做成两个独立统计链路。

### 推荐布局

- 上半区：Shell Preview
- 下半区：Final Preview
- 两侧共用 diagnostics 和 provenance inspector

或者做成一个主 preview 加一个模式切换：

- `Shell`
- `Final`

### 更推荐哪种

第一阶段更推荐模式切换，不推荐默认上下双开。

原因：

1. 当前 workbench 已经较密，双开会明显压缩可读区域
2. 两个 preview 本质是同一张表的不同状态，切换比并排更容易保持 mental model
3. provenance drawer 当前是单实例，模式切换更容易复用点击语义

如果后续要做“shell 与 final 差异对照”，再增加上下并列视图更合理。

## 与现有流程的关系

这套方案不会打破当前流程，反而是顺着现有主线往前补齐。

### 现有流程

`理解 intent -> 产出 DSL -> compile -> render_html -> preview`

### 扩展后流程

`理解 intent -> 产出 DSL -> compile_shell -> render_shell_html`

`真实数据到位 -> execute_and_bind -> render_bound_table_html`

当前 web 侧仍可以继续走统一的 `render_html(mode=...)` 门面，但核心后端主线已经按这个方向拆开。

## 最小落地顺序

建议按下面顺序推进，兼顾下一步序贯推进和当前开发主线。

### Phase 1：先冻结合同，不改 DSL

先做：

1. 在 `RenderHtmlRequest/Response` 增加 `preview_mode`
2. 明确 `shell / final` 两态语义
3. 让 `layout_graph` 在两态下保持同构
4. 在 provenance 中标记 value 来源：`empty_shell` / `computed`

这一阶段先不做复杂 mock data。

### Phase 2：补正式 shell object

先把现在的编译骨架补到能表达真正的 shell：

- `shell_spec.rs`
- `table_spec.rs`
- `plan.rs`

当前这几个文件还基本是空壳，正适合把“shell 是正式对象”补进去。

这一步里的命名歧义已经先清掉：

- `shell_spec.rs` 现在对应 `ShellSpec`
- `table_spec.rs` 现在对应 `TableSpec`
- `plan.rs` 现在对应 `TablePlan`

### Phase 3：前端做模式切换

前端只加：

- preview mode selector
- 当前 mode 标识
- 必要的视觉区分

前端不推断哪些 cell 该填占位。

### Phase 4：再考虑 mock/example data

等 shell/final 两态稳定后，再决定是否增加：

- mock data provider
- example dataset binding
- DSL/template 中的 preview preset

这样不会把“版式预览”和“示例数据执行”两个问题一次性缠在一起。

## 最终建议

推荐采纳，但按下面原则推进：

1. 不做前端本地 `XX` 填充
2. 不先加 DSL 语句
3. 先把 `preview_mode` 作为后端渲染合同
4. 先做 `shell -> final` 两态同构输出
5. 前端第一阶段先做模式切换，不急着双 preview 并列
6. 等 mock/example data 策略稳定后，再评估 DSL/template 是否需要显式声明 preview 策略

## 下一步开发建议

下一步最值得直接开工的是：

1. 冻结 `RenderHtmlRequest/Response` 的 preview mode 合同
2. 设计 `ShellSpec` / `TableSpec` / `TablePlan` 的最小字段集
3. 在 `render/html.rs` 做 shell/final 双态渲染骨架
4. 前端 workbench 增加 preview mode 切换

这条顺序兼顾：

- 当前 DSL-first 主线不被打断
- 后续 mock data 能顺势接入
- shell 与 final 不会演化成两套不同系统
