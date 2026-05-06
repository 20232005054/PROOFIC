# Summary Ordinal 与 Compare DSL 收敛设计

## 背景

`summary` 的 simple comparison 需要尽量保持轻量，不应该长成 `contrast` 的第二套 authoring。
当前真正需要人工覆写的核心点，不是 `binary / nominal / continuous` 全量声明，而是少量变量需要从 profile 默认推断里被显式提升为 `ordinal`。

同时，`compare` 语句的作者心智也需要简化：

- 只要写了 `compare`，默认就表示启用 simple comparison。
- 默认方法就是 `auto`，不需要每次显式写 `method=auto`。
- 默认分组来自 summary 主句的 `by`。
- 只有在主句没有 `by` 时，`compare by ...` 才需要承担补位作用。
- 如果主句 `by` 和 `compare by` 同时出现且不一致，应报错。

## DSL 设计

### 1. ordinal 独立声明

在 summary block 内新增独立语句：

```tdsl
summary AGE SEX RACE AVALCAT STAGE by TRT01A
  use ADSL
  ordinal AVALCAT, STAGE
  compare
end
```

语义：

- `ordinal` 只表达一件事：这些变量在 `summary compare` 中按有序分类处理。
- 它不改变变量的描述统计大类；描述统计仍然走 `categorical / binary` 那一套。
- `ordinal` 中的变量必须已经出现在 summary 主句变量列表中。

### 2. compare 简化语法

`compare` 改为支持三种形式：

```tdsl
compare
compare method=wilcoxon
compare by TRT01A
compare by TRT01A method=wilcoxon
```

规则：

- `compare` 表示启用 simple comparison。
- 未显式写 `method` 时，标准化后默认补成 `auto`。
- 未显式写 `by` 时，默认继承 summary 主句 `by`。
- 主句无 `by` 且 `compare` 也无 `by` 时，报错。
- 主句 `by` 与 `compare by` 同时出现但不一致时，报错。

### 3. compare 结果列与 policy

在 summary block 内新增两类 compare 配置语句：

```tdsl
compare_columns statistic, p_value, method
compare_policy continuous=auto_by_distribution
compare_policy categorical=auto_by_expected_count
```

语义：

- `compare_columns` 表示 comparison 单元格内部纵向条目的展示与排序。
- 当前支持：
  - `statistic`
  - `p_value`
  - `method`
- `compare_policy continuous=...` 表示连续型变量的 simple comparison 路由规则。
- `compare_policy categorical=...` 表示分类变量的 simple comparison 路由规则；binary 当前也归到这一路。

当前支持的 policy：

- continuous
  - `auto_by_distribution`
  - `parametric_only`
  - `nonparametric_only`
- categorical
  - `auto_by_expected_count`
  - `chi_square_only`
  - `fisher_only`

### 4. 自动选法阈值

为保证 `auto_by_distribution` 和 `auto_by_expected_count` 不是黑盒，这次继续补入显式阈值语句：

```tdsl
normality_rule jarque_bera
normality_alpha 0.05
expected_count_threshold 5
sparse_cell_ratio_threshold 0.2
small_sample_total_threshold 40
```

语义：

- `normality_rule`
  - 当前支持 `jarque_bera`、`skip_test`
  - 用于连续型变量在 `auto_by_distribution` 下决定是否从参数检验切到非参数检验
- `normality_alpha`
  - 正态性判断阈值
- `expected_count_threshold`
  - 分类比较中，单元格期望频数阈值
- `sparse_cell_ratio_threshold`
  - 低于期望频数阈值的格子占比阈值
- `small_sample_total_threshold`
  - 总例数阈值；总例数低于该值时，优先走 `fisher`

当前执行规则：

- continuous + `auto_by_distribution`
  - `normality_rule=jarque_bera`
  - 若正态性探针通过，则走 `t_test`
  - 若不通过，则走 `wilcoxon`
- categorical + `auto_by_expected_count`
  - 若总例数 `< small_sample_total_threshold`，走 `fisher`
  - 或任一期望频数 `< expected_count_threshold`，走 `fisher`
  - 或低期望频数格子比例 `>= sparse_cell_ratio_threshold`，走 `fisher`
  - 否则走 `chi_square`

### 5. p 值展示规则

在 summary block 内新增三条轻量语句：

```tdsl
p_value_digits 4
p_value_floor 0.0001
p_value_style threshold
```

语义：

- `p_value_digits`
  - p 值展示小数位数
- `p_value_floor`
  - 阈值显示的下界
- `p_value_style`
  - 当前支持：
    - `threshold`
    - `fixed`

当前展示规则：

- `threshold`
  - 若 `p < p_value_floor`，显示成 `<floor`
  - 否则按 `p_value_digits` 固定位数显示
- `fixed`
  - 一律按 `p_value_digits` 固定位数显示

默认：

- `p_value_digits = 4`
- `p_value_floor = 0.0001`
- `p_value_style = threshold`

## 架构收敛

### 1. summary 与 contrast 的关系

- authoring、DSL、layout 仍然分开。
- 统计执行 kernel 尽量共用。
- `summary` 只保留轻量 simple comparison route，不扩成 contrast 请求编排器。

### 2. ordinal route

第一阶段的 summary comparison route：

- `continuous`
  - `auto -> t_test`
  - `wilcoxon -> wilcoxon`
- `binary / nominal`
  - `auto -> chi_square`
- `ordinal`
  - `auto -> wilcoxon`
  - 显式 `chi_square` 时允许退回分类整体分布比较

说明：

- 这里先优先做两组比较。
- 多组 ordinal 后续再补 `kruskal / trend` 路由。
- 当前 ordinal 的 level 顺序先按 profile / observed level 顺序近似；如后续 metadata codelist 有显式顺序，再接正式排序来源。

## 前端 Authoring

### 1. Analysis Variables 卡片

已选 Analysis Variable 卡片增加轻量 `Ordinal` 按钮：

- 默认不写 DSL。
- 用户点亮后，把变量加入 `ordinal ...` 语句。
- 用户取消后，从 `ordinal ...` 语句移除。
- 删除变量时，如果它已被标为 ordinal，需要同步从 `ordinal` 语句中移除。

### 2. Compare 面板

Summary 面板继续保留 `Simple Comparison` 区，但 DSL 回写规则收敛为：

- 启用 comparison：写 `compare`
- 显式选择非 `auto` 方法：写 `compare method=...`
- 如主句没有 `by`，仍允许未来通过 `compare by ...` 承担补位
- 结果列与顺序：写 `compare_columns ...`
- 连续型 / 分类变量规则：写 `compare_policy continuous=...`、`compare_policy categorical=...`
- 正态性与稀疏表阈值：写 `normality_rule ...`、`normality_alpha ...`、`expected_count_threshold ...`、`sparse_cell_ratio_threshold ...`、`small_sample_total_threshold ...`
- p 值展示：写 `p_value_digits ...`、`p_value_floor ...`、`p_value_style ...`

## 实施范围

这次改动需要贯穿：

1. parser
2. AST
3. normalize
4. compiler snapshot
5. authoring mutation
6. render / execution
7. wasm 产物重编
8. `crates/core/tests` 集成测试

## 测试要求

至少覆盖：

1. `ordinal AVALCAT, STAGE` 能被 parser 正确解析。
2. `compare` 无参数时，normalize 能继承主句 `by` 并默认 `method=auto`。
3. 主句无 `by` 时，`compare by TRT01A` 能补位成功。
4. 主句 `by` 和 `compare by` 冲突时报错。
5. `ordinal` 变量在 summary compare 中走 ordinal route。
6. `compare_columns` 能影响 comparison 列内文本的显示项与顺序。
7. `compare_policy continuous=...` 与 `compare_policy categorical=...` 能改变 comparison route。
8. `normality_rule / normality_alpha / expected_count_threshold / sparse_cell_ratio_threshold / small_sample_total_threshold` 能改变 auto route。
9. `p_value_digits / p_value_floor / p_value_style` 能影响 comparison 列中的 p 值展示文本。
10. wasm 重新编译到 `apps/web/static/wasm`，前端 authoring snapshot 能看到 compare columns / compare policies / ordinal variables / compare settings。
