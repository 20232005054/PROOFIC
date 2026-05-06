# 前端工作台重设计

## 目标

这份文档定义当前阶段推荐采用的前端工作台结构。

目标不是把前端做成第二个统计引擎，而是把它设计成一个围绕数据理解、DSL authoring 和结果预览的高密度工作台。

## 对当前前端的判断

### 当前偏离点

当前前端骨架与后端 DSL-first 主线相比，存在三个明显偏离：

1. 还没有把“数据导入”作为工作台第一入口
2. 还没有把“DSL 编辑”和“HTML preview”放进同一主界面
3. 还没有把“首轮数据理解 / meta 属性生成”作为后端返回的重要结果

### 结论

当前前端不是错，而是还停留在 scaffold 阶段。

但如果继续沿“普通表单 + 普通预览页”的思路前进，就会和当前后端围绕 DSL、metadata、语义推断的设计越来越偏。

## 前端应该服务什么主线

前端真正要服务的是下面这条主链：

`数据导入 -> 后端首轮数据分析 -> meta 属性确认 -> DSL 编写/修改 -> 编译 -> HTML preview -> provenance 查看`

这里最重要的不是把控件做多，而是让用户和 AI 都能在同一页面里看到：

- 数据是什么
- 后端推断出了什么 meta 属性
- 当前 DSL 写了什么
- 哪些地方可以修改
- 最终 HTML 结果是什么

## 推荐页面结构

建议第一版直接采用单页工作台，不要拆成多个相互跳转的页面。

## 单页三区结构

### 左侧：数据与语义面板

负责：

- 导入数据
- 选择 demo 数据
- 展示数据集概况
- 展示变量 meta 分析结果
- 允许少量人工修正关键语义

建议包含：

- `DatasetImportPanel`
- `DatasetLibraryPanel`
- `DatasetProfilePanel`
- `VariableCatalogPanel`
- `SemanticHintsPanel`

当前实现已经进一步收敛成三块真正平级的 panel：

1. `数据与 Profile`
2. `变量预览与编辑`
3. `领域 Metadata 与 Helper`

这里的关键不是样式，而是信息层级：

- `变量预览与编辑` 必须与 `数据与 Profile` 平级，不能埋在同一个 panel 内
- 用户先看数据，再看变量，再把选择写回 DSL
- 这样变量值域、频数和编辑项才不会被上面的 dataset 摘要挤掉

当前组件拆分也应落实到代码层，而不是继续把所有模板和样式都堆在 `TableWorkbenchSurface.svelte`：

- `WorkbenchToolbar.svelte`
- `DataProfilePanel.svelte`
- `VariableWorkbenchPanel.svelte`
- `SemanticBindingsPanel.svelte`
- `AlgorithmWorkbenchPanel.svelte`
- `DslAuthoringPanel.svelte`
- `PreviewDiagnosticsPanel.svelte`
- `TableWorkbenchSurface.svelte`

其中：

- `TableWorkbenchSurface` 只负责状态编排、wasm 调用、registry 协调
- 子组件只负责单一面板渲染与局部交互

进一步下沉时，纯逻辑也不应继续留在 Svelte 组件里：

- `workbenchBootstrap.ts`
- `dslAuthoringHelpers.ts`
- `workbenchProfileActions.ts`
- `workbenchRuntime.ts`
- `workbenchDslActions.ts`
- `workbenchAiActions.ts`
- `workbenchProvenanceActions.ts`

前者负责：

- demo raw dataset 构造
- 首屏初始化流程阶段文案
- 旧版 profile 可用性判断

后者负责：

- DSL 文本解析为当前绑定快照
- population / visit / where / summary / by 的文本改写
- sample rows 提取

`workbenchProfileActions.ts` 负责：

- dataset-level override 构造
- variable-level override 构造
- AI suggestion text 转 override patch
- override patch 合并回 `ProfileOverrides`

`workbenchRuntime.ts` 负责：

- 首屏初始化流程的真实执行节点
- raw dataset / stored profile 的装载与自动重建
- DSL 编译与 HTML 渲染调用
- 当前 active population / visit 绑定的解释

contrast authoring 也应沿同一条 helper 主线继续扩，而不是回到手填表单：

- `dslAuthoringHelpers.ts`
  除了 `population / visit / method / adjust / report`，还应承接 `compare strategy / effect / pairing / subject / success level`
- `workbenchDslActions.ts`
  负责把这些候选/autofill 写回 DSL，并给出统一状态文案
- `AlgorithmWorkbenchPanel.svelte`
  负责展示 `compare strategy / effect type / pairing / subject variable / success level` 的候选与 autofill，不复制后端统计推断逻辑

在 contrast authoring 里，`reference/comparator` 也应遵循同一原则：

- `all_vs_control`
  前端只要求用户选 `reference`
- `reference_vs`
  前端允许选择 `reference + 多 comparator`
- `pairwise / trend`
  前端直接说明其会自动展开，不再要求作者手填 compare 成员

这样最终虽然仍然写回 DSL，但作者化主流程已经不是“手敲 compare 语句”，而是“选择候选 -> helper 回写 DSL”。

这些 compare 成员候选本身也不应只是裸字符串，而应至少带：

- `value`
- `label`
- `recommended control level`
- `provenance`

其中 `provenance` 当前建议至少区分：

- `retained`
  当前 DSL 已显式写入
- `recovered`
  当前 DSL 未写，但工作台根据 compile/profile/domain 自动恢复出的推荐值
- `catalog`
  只是值域候选，本轮未被选中

这样前端 authoring 面板才能真正承接“用户当前写了什么”和“系统当前推荐什么”的差异，而不是只展示一个选项列表。

## 算法面板最小闭环

当前工作台已经需要承接一条最小算法 authoring 主线：

1. 从当前 DSL 解析 `method / report`
2. 前端调用 wasm `describe_plugin_capability(method)`
3. capability 返回当前方法支持的：
   - 输入角色
   - 参数控件
   - report items
4. `AlgorithmWorkbenchPanel` 展示这些 report items
5. 用户勾选或取消 report item 后，前端直接回写：
   - `method ...`
   - `report ...`
6. 回写后继续走已有 `compile_dsl -> render_html` 主线

这里必须坚持两条边界：

- 前端不本地复制算法能力定义，而是读 wasm/core capability
- 前端不维护独立于 DSL 的算法配置真相，所有会影响结果的修改都要写回 DSL

### report item 与默认列结构

算法面板里勾选的不是纯统计字段集合，而是 `report item`。

这条规则必须固定：

- `report lsmean_ci`
  - 默认 1 个 slot / 1 列
- `report lsmean, ci`
  - 默认 2 个 slot / 2 列

所以前端面板不需要推断“用户到底想要几列”，它只需要：

- 展示 capability 给出的 report items
- 维护当前选中的 report item 列表
- 把结果回写到 `report ...` 语句

## 首屏兼容性补充

前端工作台首屏不能假设浏览器 `indexedDB` 里的 `stored profile` 永远和当前代码版本一致。

已经出现过的一个真实故障是：

- 历史缓存里的 `resolved_profile.variable_domains` 缺失
- 首屏 bootstrap 继续沿用旧 profile
- 编译请求或运行时派生逻辑直接读取该字段
- 页面报 `Bootstrap Error`
- 用户看到“无法加载内容”

因此当前约束补充如下：

- `registry` 层负责把读写的 `stored profile` 做一次归一化
- `workbenchBootstrap` 负责定义旧 profile 的兼容补齐规则
- `workbenchRuntime` 在 compile 入口仍保留最后一道空值防御

这里还要再补一条更具体的约束：

- `isStoredProfileReady` 不能只检查 `variable_catalog / variable_previews`
- 还必须检查分类变量对应的 `resolved_profile.variable_domains` 是否已经齐备

原因是如果这里放过了缺 formal domain 的旧 profile：

- `final preview` 可能因为 observed fallback 还能看到 `Female / Male`
- 但 `shell preview` 无法基于 formal levels 展开下级 level
- 用户会误以为是 shell 主线没有实现，实际上是启动链路继续吃了旧缓存

这样可以把“历史缓存兼容”收口在工作台启动链路，而不是把判空散落到每个面板组件里。

## 下一步顺序建议

1. 为 `stored profile` 增加显式 `schema_version`
2. 在 `indexedDbRegistry` 中加入按版本迁移，而不是长期依赖运行时补齐
3. 为首屏 bootstrap 增加一条“旧 profile 缺失关键切片时仍可启动”的前端检查用例

`workbenchDslActions.ts` 负责：

- population / visit / summary / by / where helper 的动作结果生成
- DSL 改写后的提示文案统一
- 返回 `nextSource + mutation + statusMessage`

这样 `TableWorkbenchSurface` 不再承担“某个 helper 应该把 DSL 改成什么、界面该提示什么”这类细粒度规则，只负责接收动作结果、触发编译和刷新页面状态。

`workbenchAiActions.ts` 负责：

- AI review packet 生成
- AI suggestion preview
- AI suggestion apply 前的 overrides 计算

`workbenchProvenanceActions.ts` 负责：

- provenance drawer 打开时的选中 cell 解释
- drawer 关闭时的状态重置

### provenance drawer 交互约束

当前 `InspectorDrawer` 采用弹窗式 drawer，而不是页面内联面板，因此关闭动作必须符合弹窗心智：

- 点击 drawer 外部遮罩应立即关闭
- 点击 drawer 内部内容区不应误关闭
- 内部关闭按钮保留，作为显式兜底入口

这样可以减少用户在查看 provenance 后的退场成本，保持“点开查看 -> 点空白关闭”的连续操作节奏。

这里要强调，“bootstrap” 在当前项目里不是框架术语，而是“首屏初始化流程”：

`读取 raw data -> 检查 stored profile -> 必要时自动重新 profile -> 装载当前选择 -> 编译 DSL / render HTML`

### 中间：DSL Authoring 面板

负责：

- 编辑 DSL
- 展示编译 diagnostics
- 提供根据 meta 属性生成 DSL 草稿的入口
- 允许用户在同一屏里直接修改 DSL

建议包含：

- `DslEditorPanel`
- `DslTemplateActions`
- `DiagnosticsPanel`

### 右侧：结果与追溯面板

负责：

- 承载后端返回的 HTML preview
- 点击 cell 查看 provenance
- 展示编译摘要

建议包含：

- `HtmlPreviewPanel`
- `CellProvenanceDrawer`
- `CompileSummaryPanel`

## 第一版核心 UX

第一版不应让用户在多个页面里来回跳。

建议交互顺序：

1. 用户导入数据，或选择 demo ADSL
2. 后端立即做首轮数据分析
3. 前端展示数据概况和变量 meta 建议
4. 前端基于 meta 属性生成 DSL 初稿
5. 用户在同一页修改 DSL
6. 用户点击编译或预览
7. 前端展示 HTML 结果和 diagnostics
8. 用户点击 cell 查看 provenance

## Demo 数据要求

第一版必须内置一个足够像真实 ADSL 的 mock demo 数据。

## Demo 数据建议

建议放一份：

- 例数不少于 `300`
- 变量数不少于 `40`
- 同时包含：
  - subject 标识
  - treatment 变量
  - analysis set 变量
  - population flag
  - baseline 连续变量
  - baseline 分类变量
  - region / country / site
  - sex / race / age / weight / bmi
  - 重要分层变量

### 为什么必须足够大

如果 demo 数据太小：

- 变量类型推断不稳定
- 用途推断不真实
- UI 无法暴露实际工作流压力
- 后续 AI 调用效果会失真

## 前端目录建议

```text
apps/web/src/
  features/
    dataset/
      components/
        DatasetImportPanel.svelte
        DatasetLibraryPanel.svelte
        DatasetProfilePanel.svelte
        VariableCatalogPanel.svelte
        SemanticHintsPanel.svelte
    authoring/
      components/
        DslEditorPanel.svelte
        DslTemplateActions.svelte
        DiagnosticsPanel.svelte
    preview/
      components/
        HtmlPreviewPanel.svelte
        CompileSummaryPanel.svelte
    provenance/
      components/
        CellProvenanceDrawer.svelte
    workbench/
      components/
        TableWorkbenchSurface.svelte
        TableWorkbenchPage.svelte
```

## 前端职责边界

### 前端负责

- 导入数据文件
- 发送数据给后端做 profiling
- 展示 profiling / metadata 结果
- 编辑 DSL
- 显示 diagnostics
- 渲染 HTML
- 展示 provenance

### 前端不负责

- 判定变量统计学类型
- 判定变量可能的领域用途
- 决定默认统计描述方法
- 组装 HTML 表结构
- 组装 provenance

## 当前最优的 UI 观念

前端不是“做表 UI”，而是“围绕 DSL 和 metadata 的统计 authoring 工作台”。

这点很重要。

如果把前端理解成“拖拖拽拽把表配出来”，就会天然和后端 DSL-first 架构冲突。

## 第一版最小闭环

当前更适合先落一个“可运行但不过度扩张”的最小闭环：

### 1. indexedDB registry

至少两个 store：

- `raw_datasets`
- `stored_profiles`

其中：

- raw data 通过 `raw_data_ref` 串起来
- profile 通过 `profile_name` 串起来

### 2. 最小 profile editor

第一版先覆盖最关键的可编辑项：

- dataset semantic overrides
- variable `label`
- variable `analysis_type`
- variable `semantic_role`

同时变量编辑区必须展示变量预览，而不是只给编辑框：

- 变量基本信息
- sample values
- top values / count
- helper 动作

## 当前 helper 约束

左侧 helper 的职责必须被限制在“改 DSL”，不能直接触发表格结果。

当前工作流应固定为：

`变量预览 / metadata helper -> 写回 DSL -> 聚焦最近改动行 -> 编译 DSL -> 后端 render HTML`

其中：

- `population helper` 优先写 `population <flag>`
- 如果当前选中的 population 值不是 `Y`，helper 暂时回退写 `where FLAG == "value"`
- `visit helper` 写 `visit <var> = "<value>"`
- 普通变量过滤 helper 继续写 `where`

- top values
- value frequency
- missing / non-missing
- sample values

这样 authoring 时才能知道过滤条件和值域到底该怎么写。

这里还要明确一个流程边界：

- profile 编辑只更新 metadata
- metadata 不直接出表
- 真正出表必须经过“写回 DSL -> 编译 DSL -> 后端 render HTML”

### 3. AI suggest review

第一版不必直接嵌入模型 SDK，但界面必须预留：

- `ProfileReviewPacket` 生成
- `ProfileSuggestionBatch` 粘贴 / 回填
- suggestion 到 patch 的 review
- apply into `StoredProfile.overrides`

### 4. DSL compile 同页展示

即使后端 HTML render 还未完全接好，工作台也应先做到：

- 同页编辑 DSL
- 同页查看 compile diagnostics
- 同页查看 normalized summaries

这样后续只需把 preview 面板从占位内容替换为后端返回 HTML。

当前这一条已经进入下一步：

- preview 面板直接渲染 wasm/core 返回的 HTML

因此第一版工作台边界已经进一步收紧为：

- 前端负责展示 HTML
- 后端负责生成 HTML

同时当前 preview 区也已经接上最小 provenance drawer：

- 点击 HTML 内带 `data-provenance-key` 的单元格
- 前端 drawer 展示当前 cell 的 provenance 钩子

## population 与 DSL 的当前落点

当前 DSL v0.1 还没有单独的 `population` 语句进入正式 grammar。

所以第一版工作台先采用更稳的 authoring helper：

- 从 `dataset_semantic_profile.population_variables` 选择 population flag
- 再从 `variable_previews` 里选择具体值
- 最终把选择写回 DSL 的 `where FLAG == "value"`

这条路线的优点是：

- 不会提前把 DSL 扩复杂
- 但 population 已经能和 DSL 编译主线形成闭环

## 当前工作台主流程

当前 UI / UX 应明确强调：

`Profile / Variable Preview -> Authoring Helper -> DSL Source -> Compile DSL -> HTML Preview`

也就是：

- 左栏帮助理解数据和变量
- 中栏负责真正 authoring
- 右栏只显示 DSL 编译后的结果

当前再增加一条交互要求：

- 左栏 helper 改写 DSL 后，中栏编辑器必须定位并高亮最近改动行

这样用户不会误以为左栏控件直接出表，而会清楚看到：

- helper 只是改写 DSL
- HTML 仍然只来自 DSL 编译

## 首屏启动要求

工作台首屏不能把“正在生成 profile”和“真的没有 profile”混成同一种空状态。

当前应明确区分三种状态：

1. `loading`
2. `bootstrap error`
3. `profile ready`

另外，`indexedDB` 里可能残留旧版 `StoredProfile`。首屏启动时如果检测到：

- `variable_previews` 缺失
- `dataset_semantic_profile` 缺失
- 或其他关键切片不完整

前端不应把它当成“已有可用 profile”，而应自动触发一次重新 profiling，把 profile 升级到当前结构。

首屏状态文案也应进一步细化，至少能看到：

- `读取 raw data`
- `检查 stored profile`
- `自动重新 Profile`
- `装载 profile 状态`
- `编译 DSL / Render HTML`

## 语义绑定映射

当前需要系统性区分两层：

1. `profile metadata`
2. `DSL 当前激活绑定`

例如：

- `population_variables` 是 metadata 候选集合
- `population ITTFL` 或 `where ITTFL == "Y"` 才是这张表当前真正激活的 population 绑定

同理：

- `visit_variable` 是 metadata
- `visit AVISIT = "Baseline"` 是 DSL 激活绑定
- `treatment_variable` 是 metadata 候选
- `by TRT01A` 是 DSL 激活绑定

而下面两类目前只有 metadata，没有 DSL 槽位：

- `grain`
- `subject_id_variable`

所以左侧最佳实践不是继续堆多个 helper 卡片，而是收成一张紧凑的“语义绑定映射表”，至少包含：

- `Concept`
- `Profile Metadata`
- `DSL Active`
- `Authoring Action`

这样可以同时解决：

- metadata 与 preview footer 看起来相同、但其实未进入 DSL 的误解
- treatment / population / visit / grain / subject id 语义层级混杂的问题
- 左栏越来越长的 UI 问题
