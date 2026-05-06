# TableOut

TableOut 是一个面向临床试验统计制表的精简型系统。

当前设计主线已经调整为：

- `DSL-first`
- `后端统一承担计算、绑定、HTML 与 provenance 生成`
- `前端只负责 DSL authoring 与结果渲染`

当前仓库处于新工程骨架阶段，核心分层如下：

- `crates/core`：DSL、领域、策略、编译、执行、绑定、渲染、审计
- `crates/wasm`：浏览器桥接与粗粒度门面
- `apps/web`：DSL 编辑与 HTML 预览工作台
- `docs`：正式文档


# 加载运行说明

常用验证：

```bash
cargo test -p tableout-core -p tableout-wasm -p stats-summary -p stats-summary-wasm
cargo test -p report-core -p report-wasm -p stats-hypothesis-tests -p stats-hypothesis-tests-wasm
cargo test -p figureout-wasm
npm --prefix apps/report-web run check
npm --prefix apps/report-web run test
npm run build:web
```

Wasm 重建规则：

```bash
npm run build:wasm:tableout
npm run build:wasm:figureout
npm run build:wasm
```

- `npm run build:wasm:tableout` 会同时重建 `tableout-wasm` 和 `report-wasm`，因为页面顶部 Compile 使用 `report-wasm`，而 `report-wasm` 静态链接 `tableout-core`。
- `npm run build:wasm:figureout` 同理会同时重建 `figureout-wasm` 和 `report-wasm`。
- `npm run build:wasm` 一次性重建所有 browser wasm 包。
