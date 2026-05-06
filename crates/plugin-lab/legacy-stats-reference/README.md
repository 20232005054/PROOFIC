# legacy-stats-reference

本目录是 Quiculator 统计代码的参考副本，来源：

```text
/Users/hk/SyncuRepo/Quiculator/wasm/stats_wasm/src
```

当前定位：

- 不加入 Cargo workspace
- 不直接被 `tableout-core` import
- 不直接编进 `tableout-wasm`
- 只作为后续拆分统计 plugin executor 的算法参考

迁移规则：

1. 先为目标统计方法定义 `PluginManifest`。
2. 再定义 `PluginExecutionRequest -> ResultAtomBundle` adapter。
3. 最后把具体算法复制到独立 executor crate。
4. 轻量/常用方法可以按 family 合包。
5. 重型方法如 Cox、MMRM、生存分析、复杂回归优先独立 wasm/native/server executor。

禁止事项：

- 禁止从正式 core 直接 import 本目录。
- 禁止让本目录成为长期稳定 API。
- 禁止插件直接输出 HTML、Plotly spec 或 table cell。
