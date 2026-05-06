# 测试与回归治理

## 目标

这份文档定义 TableOut 的测试和回归治理原则，确保 grammar、execution、binding、render、audit 这些高敏感链路可以持续演进而不破坏主线。

## 测试分层

### 1. Contract Test

用于验证：

- intent 合同
- grammar 合同
- statistical policy 合同
- provenance 合同
- output 合同

### 2. Golden Test

用于验证稳定输出：

- spec snapshot
- plan snapshot
- HTML snapshot
- ASCII snapshot

### 3. Regression Test

用于验证已知场景：

- summary happy path
- contrast candidate path
- model shell path
- missing data path
- audit click path

### 4. Unit Test

用于验证：

- 执行器
- formatter
- binding
- parser
- policy 推断

## 回归原则

1. 任何影响 cell 含义的改动都必须能回归
2. 任何影响审计链的改动都必须能回归
3. 任何影响输出结构的改动都必须能回归
4. 任何影响默认推荐的改动都必须能回归

## 最小回归集

建议第一版固定以下场景：

- summary 基线表
- contrast 组间比较表
- model 模型结果表
- 缺失值策略表
- cell provenance 点击表

