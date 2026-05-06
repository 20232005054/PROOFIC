# stats/kernel

预留给共享统计 kernel。

这里放源码级共享能力，不直接生成浏览器 lazy-load wasm package。

候选子模块：

- `linalg`：轻量线性代数和矩阵工具。
- `design`：模型矩阵、分类变量编码、contrast matrix。
- `estimands`：LSMean/EMMean、差值、比值、置信区间公共逻辑。
- `validation`：输入检查、缺失值策略、权重策略。

原则：kernel 必须保持切细和低耦合，避免一个共享 crate 把所有统计包都拖大。
