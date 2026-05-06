# DSL 编译入口与语义校验

## 目标

这份文档记录当前已经接入的 DSL 统一入口与最小语义校验。

## 当前入口

当前主入口已经接入：

- `tableout_core::compile_dsl`
- `tableout_wasm::compile_dsl`

这条入口的链路是：

`parse_document -> normalize_summary_block -> validate_normalized_summary_intent`

## 当前语义校验范围

当前语义校验只基于变量目录，先覆盖两件高价值检查：

- 变量是否存在
- 变量是否属于当前数据集

## 变量目录变化

为了减少 profile 冗余，`VariableCatalogEntry` 已不再重复携带 `dataset_name`。

当前编译入口改为显式接收：

- `dataset_name`
- `variable_catalog`

也就是把“数据集上下文”放回 request 层，而不是塞进每个变量条目里。

## 当前限制

- 还没有接变量类型推断
- 还没有接统计指标与变量类型兼容性校验
- 还没有进入 compiler 主链的后续 `TableSpec`
- wasm 当前只返回编译与标准化结果 JSON

## 下一步建议

1. 在变量目录中补变量类型字段
2. 把 `continuous/categorical/binary` 与目录类型联动校验
3. 把 `compile_dsl` 输出接到前端 diagnostics editor
4. 再接 `TableSpec` 和后续 HTML 输出主链
