# Authoring Snapshot 后端收口方案

## 1. 目标

这份文档冻结一条新的主线：

- DSL 语法解释权归后端
- 前端不再维护一份平行的 DSL 读取规则
- workbench 只消费后端返回的 authoring snapshot

要解决的核心问题是：

- 当前前端通过正则即时解析 `dslSource`
- 后端通过 parser/normalize/compile 解释 DSL
- 两边都在“读 DSL”，长期一定漂移

## 2. 一句话结论

后端应新增：

- `SummaryAuthoringSnapshot`
- `ContrastAuthoringSnapshot`

并通过 `compile_dsl` 一起返回。

前端改为：

- 从 compile 响应读取 authoring snapshot
- 不再自己正则解析 DSL

## 3. 第一阶段范围

第一阶段只做“读 DSL”收口，不做“写 DSL”收口。

### 3.1 后端新增

- `CompileDslAuthoringSnapshot`
- `AuthoringBindingSnapshot`
- `SummaryAuthoringSnapshot`
- `ContrastAuthoringSnapshot`

这些结构由 core compiler 基于标准化 intent 生成。

### 3.2 wasm / web 改造

- wasm 直接透传 authoring snapshot
- web workbench 改为消费 authoring snapshot
- 删除前端 `parseDslBindings`
- 删除前端 `parseDslAlgorithmBindings`

### 3.3 第一阶段暂不改

- `workbenchDslActions`
- 前端 DSL 文本改写 helper
- 后端 mutation facade

原因是当前先把 DSL 读取收口，能以最小风险消灭“双解析器”问题。

## 4. 第二阶段范围

第二阶段再把“写 DSL”也收口到后端。

建议新增：

- `apply_authoring_mutation`

由后端接收：

- 变更类型
- 目标 block
- 参数 payload

后端返回：

- 新 DSL 文本
- 新 authoring snapshot

这样前端就不再维护 DSL 拼接规则。

## 5. 设计原则

## 5.1 后端维护语法与语义

后端维护：

- 语法结构
- 默认值补全
- block 边界
- 组合合法性

前端不再复制这些规则。

## 5.2 前端维护交互，不维护 DSL 解释

前端仍负责：

- 表单展示
- 推荐候选
- 用户交互流程
- 局部临时状态

但不负责：

- DSL 文法理解
- 关键 authoring 语义抽取

## 5.3 共享“快照合同”，不共享“解析逻辑”

前端和后端可以共享 authoring snapshot 合同。

但不应共享两份解析器实现。

## 6. 第一阶段落地效果

完成后会形成：

- DSL 源文本
- 后端 compile
- 返回 `normalized_* + contracts + authoring`
- 前端只消费 `authoring`

这样 DSL 语法的任何变化只需改后端。

## 7. 后续主线建议

建议顺序：

1. 第一阶段完成后端 authoring snapshot 收口
2. 清理前端遗留的 DSL 读取 helper
3. 第二阶段引入后端 mutation facade
4. 最后把前端 DSL 写回逻辑整体下沉

## 8. 当前结论

如果目标是让 workbench 的 authoring 状态紧跟 DSL 语法，

最科学的方案不是：

- 继续强化前端正则

而是：

- 让后端成为 DSL 的唯一解释器
- 让前端只消费解释结果

## 9. 当前推进状态

截至本轮，已经完成：

1. 第一阶段
   - `compile_dsl` 返回后端权威 authoring snapshot
   - 前端不再正则解析 DSL 获取 authoring 快照
2. 第二阶段的第一步
   - 已新增 `apply_authoring_mutation`
   - workbench 常用 DSL 写回动作已从前端 helper 下沉到后端 mutation facade
3. 第二阶段的第二步
   - 已新增 `apply_authoring_mutation_and_compile`
   - workbench mutation 现在可直接拿到 mutation 后的 compile snapshot
   - 前端组件层已改为通过统一 runtime 执行 mutation -> compile -> render
4. 多 block 精度增强
   - authoring snapshot 已显式携带 `block_index`
   - mutation 请求已支持按 `block_index` 定位目标 block
   - 当前 workbench 已把 active block index 贯穿到 mutation 主线
5. render 主线收紧
   - `RenderHtmlRequest` 已支持直接携带 `compile_response`
   - workbench runtime 已优先复用已有 compile 结果
   - render 阶段已减少一轮不必要的重复 compile
6. Workbench 多 block 导航
   - toolbar 已显式展示当前文档中的全部可导航 block
   - 当前激活 block 会驱动 authoring panel、DSL 绑定回显与 mutation 目标
   - workbench 已具备多 block 激活态，而不再固定消费第一个 block

当前仍未完成的部分是：

- 更细粒度的 block 定位、多 block 文档定向 mutation
- 未来若支持并排 block 编辑，还需要引入更强的 block 级上下文视图

## 10. 本轮排障补充

本轮发现了一个容易反复踩中的运行时问题：

- 前端已经依赖 `compileResponse.authoring`
- 但浏览器实际加载的 `apps/web/static/wasm` 可能还是旧产物
- 旧版 wasm 返回的 `compile_dsl` JSON 不含 `authoring`
- 导致 workbench 在响应式阶段访问 `summary_snapshots / contrast_snapshots` 时直接抛错

表现为：

- toolbar 显示“当前文档尚未解析出可导航 block”
- 首屏看起来像卡在 “编译 DSL / Render HTML”
- 实际上 summary HTML 可能已经出来，但 authoring 导航链已经断掉

这轮已经做了两层修正：

1. 前端 authoring adapter 增加空值兼容
   - `authoringSnapshots.ts` 不再假定 `compileResponse.authoring` 一定存在
   - 即便浏览器暂时拿到旧响应，也不会因为空指针把整个 workbench 炸掉
2. 重新构建静态 wasm 产物
   - 重新执行 `wasm-pack build crates/wasm --target web --out-dir ../../apps/web/static/wasm`
   - 确保浏览器真实加载到包含 `authoring` 与 mutation 新导出的 wasm 包

因此，后续这条主线需要补一条工程纪律：

- 只改 Rust 源码并不足以让 workbench 用到新 contract
- 只要 wasm facade / response contract 发生变化，就必须同步重建 `apps/web/static/wasm`

下一步建议继续沿主线推进：

- 给 preview/provenance 明确挂接当前 active block
- 再补一层更强的 block 级上下文视图

## 11. Preview / Provenance 跟随 Active Block

本轮继续把多 block 主线往前收口，目标是解决一个关键断点：

- 左侧 authoring panel 已经能切换 active block
- 但右侧 preview / provenance 仍可能继续显示第一个 block 的结果

这会导致用户看到的现象是：

- toolbar 已经切到 `Summary #2` 或 `Contrast #2`
- 但 HTML preview 仍是 `#1`
- 点击 preview 中的 cell 后，drawer 打开的 provenance 也还是上一块的上下文

### 11.1 本轮改动

1. render request 显式携带 `active_block_index`
   - 前端在 compile 后 render、mutation 后 render、block 切换 rerender 三条路径上，都把当前 active block index 传给后端
2. compile contract 显式携带 `block_index`
   - `CompiledSummaryContract`
   - `CompiledContrastContract`
   - 这样 render 层不再靠“第一个 contract”猜当前 block
3. render / shell / execute_and_bind 都按 active block 选 contract
   - summary 选择对应 `block_index` 的单个 contract
   - contrast 选择对应 `block_index` 的整组 fanout contracts
4. block 切换会主动 rerender 并关闭旧 provenance drawer
   - 避免继续沿用上一个 block 的 HTML 和 cell provenance
5. preview diagnostics 面板显式展示当前 active block
   - 当前 block 标题
   - 当前 block authoring snapshot
   - 当前 block 对应 contracts

### 11.2 当前效果

到这一步，多 block 主链已经变成：

- toolbar 切 active block
- authoring panel 跟随 active block
- mutation 写回目标 block
- preview 重新渲染目标 block
- provenance drawer 只解释当前 block 的 cell / layout 节点

也就是说，当前 workbench 的“读、写、看、查”已经基本都围绕 active block 对齐。

### 11.3 下一步建议

下一步最值得继续的是：

- 让 `normalized_*` 视图也显式带 `block_index`
- 这样 preview diagnostics 就能不仅展示 contract，还能精确展示当前 block 的 normalized intent

也就是说，当前主线已经从：

- 前端读 DSL
- 前端写 DSL

推进到：

- 后端读 DSL
- 后端写 DSL
- 后端执行 mutation 后直接返回 compile snapshot
- mutation 可按 block 精确定位
- 前端只做交互编排与结果展示
