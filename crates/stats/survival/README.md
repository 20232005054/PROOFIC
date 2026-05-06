# stats/survival

生存分析方法族统一放在 `stats-survival` 包中。KM、log-rank、Cox PH 在临床报告中通常共同出现，数据合同都围绕 time/event/strata/model 展开，保持同包内聚；FigureOut/TableOut 通过 method key 按需加载 wasm，不把生存分析默认塞进基础 summary 或 hypothesis 包。

当前 method key：

- `survival.km`：输出 `survival`、`survival_ci95`、`censor`、`risk_table_n`，以及 group-level `n`、`event_n`、`censor_n`、`followup_total`、`followup_mean`、`followup_median`、`median_survival`、`median_survival_ci95` atoms。
- `survival.logrank`：输出组间比较的 `p_value`、`statistic`、`df`、`method` atoms。默认不传扩展字段时保持普通 unstratified log-rank；可通过 request 的 `strata_keys` 做 stratified log-rank，并通过 `weight: { rho, gamma }` 做 Fleming-Harrington weighted log-rank。加权方法名统一显示为 `FH(rho,gamma)`，并标注 early / late emphasis。
- `cox_ph.fit`：输出 `hazard_ratio`、`hazard_ratio_ci95`、`beta`、`se`、`z_value`、`p_value` atoms，并附带 `ph_test`、`ph_p_value`、`ph_global_p_value`、`ph_global_status` 形式的 PH 假设检验摘要。
- `survival.rmst_contrast`：按 strata 计算 RMST/RMTL 及区间，并输出 RMST difference、CI、Wald `p_value`。支持 `pairwise` 与 `all_vs_control`。
- `rmst.regression.fit`：使用 RMST pseudo-values 拟合回归模型，输出系数、稳健 HC1 标准误、CI、Wald p 值、整体 Wald 检验和拟合摘要。

诊断与备注：

- `survival.logrank` 在执行前输出 preflight diagnostics：总观察数、完整观察数、每个 stratum/group 的 `n/events/censored`。分层分析额外输出 `stats.survival.logrank_strata_summary`，包含 strata 总数、有效 strata 数和 skipped strata 数。如果某些 stratum 内少于两个比较组，会给 warning；如果所有 stratum 都被 treatment 完全混淆，会提示 covariance matrix 可能 singular。
- `cox_ph.fit` 和 `rmst.regression.fit` 在拟合前输出 complete-case diagnostics：总观察数、完整观察数、参数数，以及按 time/event/predictor 分类的剔除原因。完整样本不足时先给 warning，再由拟合层返回 error。
- `survival.rmst_contrast` 输出每组 RMST preflight counts 和最大随访时间。显式 `tau` 超过任一组最大随访时间时给 warning，提醒估计会延续最后一个 KM step。
- Report Web 不把 routine survival preflight info 放进全局 diagnostics 流，避免淹没真正需要处理的 warning/error。正常执行时只在表下注释显示压缩摘要；warning/error 继续走统一 diagnostic note。这样用户能在表边看到必要的数据结构摘要，同时 diagnostics 面板只保留需要行动的问题。

Cox PH 诊断展示：

- PH 检验归入模型诊断，不作为 `contrast`。TableOut 提供通用 `model_diagnostics_table`，并给 Cox 提供专用语义 pattern `cox_ph_diagnostics`；两者都复用 `model_diagnostics_layout`。
- `cox_ph.fit` 除 coefficient atoms 外，还输出 term-level `ph_status`、`ph_p_value`，以及 Global 行上的 `ph_status`、`ph_p_value`、`ph_global_p_value`。为了让诊断表不出现大量空格，term 行也携带同一个 global p 值。
- `cox_ph.fit` 还输出 `diagnostic=schoenfeld_residual` 的 listing atoms：维度包含 `model_term`、`time`、`log_time`，数值为 Schoenfeld residual。FigureOut 的 `cox_ph_diagnostic_plot` 可通过 `from #tbl-cox-ph` 复用 Cox 表执行结果，并用 `term TRT01A` 过滤某一模型项或同一变量展开出的哑变量项。

边界：

- `event` 在 demo 绑定层默认采用 ADaM TTE 口径：`CNSR = 0` 表示事件，非 0 表示删失。
- `survival.logrank` 的比较组默认仍由 observation 的全部 `dimensions` 组合得到，保持旧请求兼容。传入 `strata_keys` 后，这些 dimension key 只用于分层；比较组由剩余 dimensions 组合得到。分层 log-rank 在每层内按风险集计算 O-E 与协方差，再跨层相加，最终输出合并 chi-square、df 和 p 值。
- Weighted log-rank 第一阶段实现 Fleming-Harrington family：事件时点权重为 pooled KM 的 `S(t-)^rho * (1 - S(t-))^gamma`，并在 O-E 上乘 `w`、方差上乘 `w^2`。`rho=1,gamma=0` 显示 `FH(1,0)` 并标注 early emphasis；`rho=0,gamma=1` 显示 `FH(0,1)` 并标注 late emphasis；`rho>0,gamma>0` 标注 middle follow-up emphasis；默认 `rho=0,gamma=0` 与普通 log-rank 等同。`rho/gamma` 必须有限且 `>= 0`。
- `median_survival_ci95` 默认用 Greenwood log-log KM 置信带反推 median survival 的 Brookmeyer-Crowley 风格区间；未估计的一侧输出 `NE`。
- Cox v1 是基础 Cox PH，支持 profile 驱动的分类变量哑变量编码；PH 检验先使用 Schoenfeld residual 与 `log(time)` 相关性的近似摘要，用于报告备注和早期质量提示。后续如果进入正式模型诊断模块，应替换为完整 Grambsch-Therneau scaled Schoenfeld score test，并补齐图形诊断。
- RMST 单因素比较默认 tau 为各 strata 最大观察时间的最小值；显式传入 `tau` 时必须有限且 `>= 0`。RMST difference 的标准误第一阶段按两组 RMST 方差独立相加近似。
- RMST regression 默认 tau 为完整样本最大观察时间；使用 pseudo-value OLS 与 HC1 robust covariance。它适合 PH 假设不稳定时作为 Cox PH 之外的替代估计，但正式出表仍需要在 DSL 层明确 tau 与 estimand 文案。
- `survival.logrank`、`cox_ph.fit`、`survival.rmst_contrast` 和 `rmst.regression.fit` 已注册为 TableOut 可识别方法；完整 survival summary table 的 projection/layout 合同后续再落。

推进路径：

1. Cox 表先默认产出 PH 假设备注：全局 p 值 `>= 0.05` 标记为 `met`，否则标记为 `violated`。这只是模型适用性提示，不自动改写 HR 估计。
2. survival contrast 第一阶段继续围绕 `survival.logrank`：统计核已支持普通、stratified 和 Fleming-Harrington weighted log-rank；下一步再展开 all-vs-control、pairwise 的 comparison contract，以及 DSL 层对 `strata_keys`/`weight` 的显式 authoring。
3. PH 不成立时的替代估计走 RMST/RMTL 路线：统计核已迁入 `stats-survival`，下一步要把 DSL pattern、authoring 面板和默认表壳补齐。
