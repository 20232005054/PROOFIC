# 85. History Bug: Summary Authoring 的 Analysis Variables 只剩占位项

## 背景

Summary Authoring 面板里，`Analysis Variables` 设计上应直接展示 `profile.resolved_profile.variable_catalog` 的全部变量，不再做前端筛选。

本次线上现象却是：

- `Analysis Variables` 下拉只有一项：`选择后直接加入`
- `Group Variable` 也表现异常，像是没有拿到完整变量集
- 但浏览器 IndexedDB 里，`rawHeaderCount`、`profileColumnCount`、`profileCatalogCount` 实际都已经对齐

这说明问题不在 profiling 数据本身，而在前端响应式更新链路。

## 现象复盘

浏览器控制台检查结果如下：

- `Analysis Variables` 下拉的 `optionCount = 1`
- `rawHeaderCount = 46`
- `profileColumnCount = 46`
- `profileCatalogCount = 46`

也就是说：

1. raw CSV 是完整的
2. profile 里的 `resolved_profile.variable_catalog` 也是完整的
3. 只有 Summary Authoring 面板没有把这批数据重新渲染出来

## 根因

根因是 Svelte 响应式语句写法不正确。

当时面板里使用了类似下面的写法：

```ts
$: variableCandidates = variablesByType();
```

而 `profile`、`rawCsvText` 的读取发生在 `variablesByType()` / `buildAnalysisCatalog()` 的函数体内部。

这会触发一个容易忽略的 Svelte 行为：

- Svelte 只追踪响应式语句表面上直接引用到的变量
- 不会自动追踪函数体内部读取到的闭包变量

于是首屏在 `profile = null` 时，这条响应式语句先算出空候选；
等后续 `profile` 真正加载完成时，因为响应式语句表面并没有显式引用 `profile`，Svelte 不会重新执行这条计算。

最终表现就是：

- 数据已经到了
- 面板仍停留在首屏的空结果

## 修复方案

修复方式是把依赖显式展开到响应式语句里，而不是藏在函数体内部：

```ts
$: analysisCatalog = buildAnalysisCatalog(
  profile?.resolved_profile.variable_catalog ?? [],
  rawCsvText,
);
```

并把 `buildAnalysisCatalog` 改为显式参数形式，不再直接读取闭包里的 `profile` / `rawCsvText`。

这样做之后：

- `profile` 变化会触发重新计算
- `rawCsvText` 变化也会触发重新计算
- `Analysis Variables` 能在 profile 到位后正确刷新

## 同期加固

除了响应式修复，这次还顺手补了两层防御，避免历史缓存继续放大问题：

### 1. demo raw seed 自愈

如果浏览器 IndexedDB 中的 demo raw CSV 与当前仓库内置 demo 不一致，会自动覆盖 raw，并删除旧 profile，强制重新 profile。

目的：

- 避免旧 demo 数据长期驻留
- 避免 authoring 面板一直吃旧列集

### 2. stored profile 完整性校验

`isStoredProfileReady(...)` 不再只检查 `variable_catalog` 非空，而是要求：

- `resolved_profile.variable_catalog.length`
- 必须与 `dataset_profile.column_count`

保持一致。

如果不一致，就把该 profile 判定为 stale profile，首屏自动 reprofile。

## 经验教训

这次问题的误导性很强，因为表面上看起来像：

- wasm 没更新
- profile 还在走旧函数
- 浏览器拿了旧缓存

但真正的致命点其实是：

- 数据对
- 渲染没更新

后续排查这类问题时，建议优先把问题拆成两层：

1. 数据层是否正确
2. 组件是否真正订阅了这份数据

如果 IndexedDB / profile / API 返回值都对，而界面仍空，优先怀疑：

- Svelte 响应式依赖没有显式写出来
- 派生状态在首屏空值时被冻结

## 关联文件

- `/Users/hk/SyncuRepo/TableOut0405/apps/web/src/features/workbench/components/SummaryAuthoringPanel.svelte`
- `/Users/hk/SyncuRepo/TableOut0405/apps/web/src/features/workbench/workbenchRuntime.ts`
- `/Users/hk/SyncuRepo/TableOut0405/apps/web/src/features/workbench/workbenchBootstrap.ts`
