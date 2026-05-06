# 真实数据导入与 Dataset Registry 规划

这份文档定义真实数据接入主线。当前前端已经有内置 demo `ADEFF`，但它只是执行链路占位；正式系统应把数据导入、profile、role binding 和 executor 输入绑定统一收敛到 `DatasetRegistry`。

## 1. 当前结论

真实数据导入时，不应改 TableOut / FigureOut DSL parser，也不应改 `ExecutionPlan` 合同。

推荐做法是：

```text
demo dataset 常量
  -> createDemoDatasetRegistry()
  -> DatasetRegistry
  -> Clarion Dataset Registry Panel
  -> plugin executor request builder
```

后续接真实数据时，只替换 registry provider：

```text
imported datasets / indexedDB / local project store
  -> createImportedDatasetRegistry()
  -> DatasetRegistry
  -> 同一套 Clarion 面板与 plugin executor
```

这样 `use ADEFF` 的语义保持稳定：DSL 只声明要用哪个 dataset；具体 dataset 从哪里来、如何存储、是否来自上传文件，由 registry provider 负责。

## 2. DatasetRegistry 合同职责

前端最小合同已经成立：

```ts
type DatasetRegistry = {
  resolve(name?: string): DatasetView | null;
  profiles(): DatasetProfile[];
};
```

职责边界：

- `resolve(name)` 返回可执行的数据视图，供 plugin executor 生成统计方法输入。
- `profiles()` 返回轻量 profile，供 Clarion 展示数据集状态、字段、行数和后续 schema 诊断。
- registry provider 可以来自 demo 常量、用户上传、IndexedDB、项目文件、后端 API 或本地 native sidecar。
- TableOut / FigureOut core 不直接读取真实数据；core 只输出 canonical IR 和 execution plan。
- plugin executor 不直接知道数据来源；它只通过 registry 解析 dataset。

## 3. 真实数据导入流程

第一版真实数据导入建议分成五步：

1. 用户导入 CSV / TSV / JSON，后续再扩展 XPT / SAS7BDAT / Parquet。
2. 前端或 wasm sidecar 解析为 `DatasetView`。
3. profiling 生成 `DatasetProfile` 和后续的 `DatasetSemanticProfile`。
4. registry provider 注册数据集名称，例如 `ADEFF`、`ADSL`、`ADAE`。
5. report compile 后，execution node 根据 block 中的 `use <dataset>` 从 registry 取数执行。

关键点：导入动作更新 registry，不回写 DSL。只有用户明确修改 block 的 `use`、变量名或 population 时，才回写 Markdown source。

## 4. 后续需要补的 profile 字段

当前 `DatasetProfile` 只有：

- `name`
- `row_count`
- `columns`

真实数据导入需要逐步扩展：

- 字段类型推断：numeric / categorical / date / datetime / boolean / text。
- missing profile：缺失比例、空字符串、特殊缺失码。
- 分组变量枚举：level、频数、排序、显示 label。
- 关键角色：subject id、treatment、visit、analysis value、baseline、change、population flag。
- 配对/纵向结构：subject key、visit key、time ordering。
- provenance：文件名、导入时间、hash、行列数、profile 版本。

这些内容应进入 profile / semantic profile，不应塞进 DSL block。

## 5. UI 落点

短期：

- Clarion 侧显示 Dataset Registry 面板。
- Fabric 侧不直接显示整份数据，避免污染 Markdown authoring。
- compile 后显示每个 block 引用的数据集、字段和缺失状态。
- `apps/report-web` 已新增 `/datasets` 独立页面：
  - 主页 topbar 右侧 `Datasets` 按钮以新页面打开该路由。
  - 页面读取同一个 React `DatasetRegistry` 数据源，展示当前 demo + imported datasets。
  - 页面可查看 dataset 行数、变量数、变量 label/type/role/levels。
  - CSV/TSV/text 和 Excel 第一张 worksheet 导入会解析为 `DatasetView`，写入浏览器 localStorage，并通过 registry provider 合并到执行数据源。
  - CSV 导出从当前 `DatasetView` 生成，不经过 DSL 或 Clarion artifact。
  - SAS 导入入口已经保留，但当前未接入 sas7bdat / xpt 解析适配器；UI 会明确提示，不会伪造成功导入。

中期：

- 增加独立 Data Workspace 或右侧 data drawer。
- 支持导入、预览、字段类型修正、角色绑定。
- 从字段/role 面板一键插入或修改 DSL 中的 `use`、变量名、population。

长期：

- registry 支持项目级数据资产管理。
- 支持 raw dataset 与 profile 分离存储。
- 支持审计包记录 dataset snapshot 与 hash，保证结果可回放。

## 6. 不做的事

当前阶段不做：

- 不把真实数据塞进 Markdown source。
- 不让 TableOut / FigureOut parser 读取文件。
- 不在每个统计 plugin 里重复实现数据导入。
- 不让 demo dataset 常量长期成为执行入口。

这个边界可以防止后续数据导入、统计执行、DSL 编辑三条线互相缠死。
