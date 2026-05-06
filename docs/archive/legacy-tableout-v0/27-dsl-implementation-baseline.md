# DSL 实现基线

## 目标

这份文档记录当前 `crates/core` 中已经落地的 DSL 基线实现，作为后续 parser、compiler、diagnostics 扩展的起点。

## 当前实现范围

已在 `crates/core/src/dsl/` 中建立：

- `lexer`
- `parser`
- `ast`
- `diagnostic`
- `normalize`

并在 `intent` 中建立：

- `NormalizedSummaryIntent`

## 当前实现边界

### 已覆盖

- `summary ... by ... end` block
- `use`
- `where`
- `stats`
- `compare`
- `show`
- `title`
- `SourceSpan` 绑定 diagnostics
- `summary` 的默认值标准化

### 暂未覆盖

- 变量目录驱动的语义校验
- 多 grammar block
- contrast / model parser
- compiler 主链接线
- provenance 接 DSL 语句引用

## 当前代码落点

- [dsl/mod.rs](/Users/hk/SyncuRepo/TableOut0405/crates/core/src/dsl/mod.rs)
- [dsl/lexer.rs](/Users/hk/SyncuRepo/TableOut0405/crates/core/src/dsl/lexer.rs)
- [dsl/parser.rs](/Users/hk/SyncuRepo/TableOut0405/crates/core/src/dsl/parser.rs)
- [dsl/ast.rs](/Users/hk/SyncuRepo/TableOut0405/crates/core/src/dsl/ast.rs)
- [dsl/diagnostic.rs](/Users/hk/SyncuRepo/TableOut0405/crates/core/src/dsl/diagnostic.rs)
- [dsl/normalize.rs](/Users/hk/SyncuRepo/TableOut0405/crates/core/src/dsl/normalize.rs)
- [normalized_summary_intent.rs](/Users/hk/SyncuRepo/TableOut0405/crates/core/src/intent/normalized_summary_intent.rs)

## 设计约束

- lexer 只覆盖冻结词法，不提前扩 `v0.2`
- parser 只覆盖 `summary block`
- normalizer 只做补全、冲突检查和来源标记
- diagnostics 必须回到 `SourceSpan`

## 下一步建议

1. 把 `parse_document -> normalize_summary_block` 接到 facade 或 compiler 入口
2. 接入变量目录，补语义层校验
3. 把 diagnostics 返回到前端 editor
4. 再扩 contrast / model
