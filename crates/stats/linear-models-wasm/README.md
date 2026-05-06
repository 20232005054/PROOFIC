# stats/linear-models-wasm

预留给 `stats-linear-models` 的浏览器 wasm facade。

目标入口保持统一：

```text
manifest_json()
execute_method_json(method_key, request_json)
```

只有用户实际运行 ANCOVA、LSMean、线性 contrast 等方法时，前端才加载这个 wasm package。
