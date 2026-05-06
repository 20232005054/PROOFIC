# AI Dataset Context Pack 与 DSL 自动生成架构规划

## 0. 背景与目标

Proofic / TableOut 当前主线是：

```text
用户目的
  -> Fabric Markdown source
  -> fenced {tableout}/{figureout} DSL block
  -> report-core compile
  -> TableOut / FigureOut Canonical IR
  -> plugin executor
  -> Clarion artifact / review loop
```

下一阶段 AI 自动化编程和 AI 统计分析的关键问题不是“让模型看到所有数据”，而是：

1. AI 必须准确知道当前项目有哪些 dataset。
2. AI 必须知道每个 dataset 的粒度、key、变量、类型、role、levels 和重要风险。
3. AI 必须能把“用户目的 + 数据上下文 + DSL 语法/Pattern 约束 + 当前 Markdown source”合成一个短而稳定的上下文。
4. AI 输出必须是可验证、可回放、可自动 patch 的结构化结果，而不是只输出一段自然语言。

本文定义 `DatasetContextPackV1`、`AiDslCompositionContextV1` 和 `AiDslDraftV1` 的规划，并给出与 React / Rust-WASM / DSL compiler / plugin executor 的架构结合方式。

## 1. 当前工程基线

当前已经存在的前端数据主线：

```text
apps/report-web/src/features/data-workspace/
  datasetView.ts        DatasetView / profileDataset / variable role inference
  datasetRegistry.ts    DatasetRegistry resolve/profiles/snapshot 合同
  demoDatasets.ts       当前 demo dataset provider
  datasetStore.ts       demo + imported dataset store
  DatasetsPage.tsx      /datasets 数据集页面
```

当前已经存在的编译主线：

```text
apps/report-web
  -> report-wasm.compile_report_json
  -> report-core
  -> tableout-core / figureout-core
  -> CanonicalTable / CanonicalFigure
```

当前设计边界仍然成立：

- DSL block 只声明 `use <dataset>`、变量、method、pattern、report items 等意图。
- 真实数据不进入 Markdown source。
- TableOut / FigureOut core 不读取文件，也不直接读取浏览器 localStorage。
- plugin executor 只通过 `DatasetRegistry.resolve(name)` 获取可执行 `DatasetView`。
- AI 上下文也应通过 registry / profile / compiler contract 生成，不应绕开这些合同直接读 raw UI 状态。

## 2. AI 上下文设计原则

结合目前 AI 集成最佳实践，Proofic 的 AI 上下文应遵守以下原则。

### 2.1 结构化优先，不写散文

AI 最容易稳定识别的是：

- YAML / JSON 结构。
- 固定字段名。
- 明确 enum。
- 少量示例。
- 短 levels 列表。
- 显式 warnings / constraints。

不推荐：

- 大段自然语言描述。
- 把 raw data 全量塞进 prompt。
- 每次都给全部 dataset 的全部变量。
- 让 AI 从 UI 文案或 HTML 中反推数据结构。

### 2.2 上下文分层，而不是一次性全量

建议分成四种上下文预算：

```text
compact   常驻上下文：全项目 dataset inventory + 关键变量
focused   当前 dataset：完整变量 catalog + profile + warnings
task      当前用户目的：只包含相关 dataset / variables / filters / DSL pattern
debug     调试上下文：可展开更多 raw profile、sample rows、compiler diagnostics
```

AI 自动生成 DSL 时默认使用 `task`，必要时附带 `compact`。只有用户明确要求“分析数据结构”或“解释变量”时，才使用 `focused`。

### 2.3 显式表达粒度和统计风险

统计分析里 AI 最常犯的错误不是语法错误，而是粒度错误。例如：

- 在 longitudinal dataset 中把行数当作受试者数。
- 在 AE event-level dataset 中直接 count rows 作为 subject incidence。
- 按 visit label 字母排序，而不是按 AVISITN 排序。
- 忘记 population flag。
- 对不同 PARAMCD 混在一起做 summary。

所以 context pack 必须显式包含：

```yaml
grain:
  description: one_row_per_subject_visit_parameter
  repeated_subjects: true
  subject_key: USUBJID
warnings:
  - Do not count rows as subjects without distinct USUBJID.
  - Use AVISITN to order AVISIT.
```

### 2.4 输出必须结构化并可校验

AI 输出不应只是：

```text
Here is the DSL...
```

而应输出类似：

```json
{
  "contract": "ai_dsl_draft.v1",
  "patch_intent": "replace_block",
  "target_block_id": "tbl-efficacy-week12",
  "dsl": "...",
  "title": "...",
  "description": "...",
  "assumptions": [],
  "validation_expectations": []
}
```

前端 / backend 必须能：

1. 用 JSON schema 校验 AI 输出。
2. 将 DSL 放进 report source patch。
3. 调用 Rust-WASM compiler 验证 DSL。
4. 把 diagnostics 再反馈给 AI 做修复。

OpenAI 官方 Structured Outputs 强调让模型输出符合 JSON Schema，减少漏字段和 enum 幻觉；Function Calling / tool calling 强调让模型通过工具访问应用数据，而不是依赖训练记忆。这两个原则都适合我们的 DatasetRegistry + DSL compiler 架构。

参考：

- OpenAI Structured Outputs: <https://platform.openai.com/docs/guides/structured-outputs>
- OpenAI Function Calling / Tool Calling: <https://platform.openai.com/docs/guides/function-calling>

## 3. DatasetContextPackV1

`DatasetContextPackV1` 是给 AI 的数据上下文，不是 UI 展示模型，也不是 raw dataset。

### 3.1 顶层结构

建议使用 YAML 作为 prompt 内部格式，使用 JSON Schema / TypeScript / Rust struct 作为工程合同。

```yaml
contract: dataset_context_pack.v1
scope: compact | focused | task | debug
generated_at: "2026-05-06T00:00:00Z"
token_budget:
  target_tokens: 1800
  truncation_policy: summarize_levels_and_examples
inventory:
  datasets: []
datasets: {}
relationships: []
global_warnings: []
```

### 3.2 compact inventory

`compact` 是常驻上下文，用来告诉 AI 当前项目有哪些数据。

```yaml
inventory:
  datasets:
    - name: ADSL
      rows: 320
      variables: 22
      role: subject_level
      grain: one_row_per_subject
      key: [USUBJID]
      domains: [demographics, treatment, population]
      important_variables: [USUBJID, TRT01A, AGE, SEX, ITTFL, SAFFL]
    - name: ADEFF
      rows: 900
      variables: 20
      role: longitudinal_measure
      grain: one_row_per_subject_visit_parameter
      key: [USUBJID, PARAMCD, AVISITN]
      domains: [efficacy, pulmonary_function]
      important_variables: [USUBJID, TRT01A, PARAMCD, AVISIT, AVISITN, AVAL, CHG]
```

字段含义：

- `role`: AI 用来快速判断该 dataset 的统计语义。
- `grain`: 防止粒度错误。
- `key`: 表示推荐唯一键或分析键，不要求每张表都有完全唯一 key。
- `domains`: 给 AI 做 dataset selection。
- `important_variables`: 每张表只给最关键变量，避免 token 爆炸。

### 3.3 focused dataset catalog

`focused` 用于当前选中 dataset 或用户问题明确指向某张表时。

```yaml
datasets:
  ADEFF:
    rows: 900
    variables: 20
    grain:
      description: one_row_per_subject_visit_parameter
      subject_key: USUBJID
      repeated_subjects: true
      parameterized: true
      visit_order_variable: AVISITN
    default_filters:
      population: EFFFL == "Y"
    variables:
      USUBJID:
        label: Subject ID
        type: string
        role: subject_id
        missing: {n: 0, pct: 0}
        examples: [SUBJ001, SUBJ002, SUBJ003]
      TRT01A:
        label: Treatment
        type: categorical
        role: treatment
        missing: {n: 0, pct: 0}
        levels:
          total: 3
          shown: 3
          values:
            - {value: Placebo, n: 300}
            - {value: Drug A, n: 300}
            - {value: Drug B, n: 300}
      AVISIT:
        label: Visit
        type: ordinal
        role: visit
        order_by: AVISITN
        levels:
          total: 5
          shown: 5
          values:
            - {value: Baseline, n: 180, order: 0}
            - {value: Week 4, n: 180, order: 4}
            - {value: Week 8, n: 180, order: 8}
            - {value: Week 12, n: 180, order: 12}
            - {value: Week 16, n: 180, order: 16}
      CHG:
        label: Change from baseline
        type: continuous
        role: change_from_baseline
        missing: {n: 0, pct: 0}
        summary: {n: 900, mean: 0.42, sd: 0.31, min: -0.35, max: 1.42}
        related_variables:
          baseline: BASE
          observed_value: AVAL
    warnings:
      - Filter PARAMCD before summarizing AVAL or CHG.
      - Use AVISITN to order AVISIT.
      - Count distinct USUBJID when reporting subject counts.
```

### 3.4 task context

`task` 是最重要的 AI 输入。它把用户目的和 dataset profile 裁剪到当前任务。

```yaml
analysis_context:
  user_goal: Summarize Week 12 FEV1 change from baseline by treatment.
  recommended_engine: tableout
  primary_dataset: ADEFF
  task_kind: summary
  pattern_candidates:
    - visitwise_efficacy_summary
    - change_from_baseline_contrast
  filters:
    PARAMCD: FEV1
    AVISIT: Week 12
    EFFFL: Y
  grouping:
    treatment: TRT01A
  analysis_variables:
    - CHG
  supporting_variables:
    - USUBJID
    - AVISIT
    - AVISITN
    - PARAMCD
    - BASE
    - AVAL
    - EFFFL
  suggested_stats:
    continuous: [n, mean, sd, median, q1, q3]
  title_candidates:
    - Change from Baseline in FEV1 at Week 12 by Treatment
  cautions:
    - ADEFF is longitudinal; filter visit and parameter before summary.
```

这层上下文应由系统自动构造，不依赖用户手写。

## 4. 变量 profile 字段规划

当前 `DatasetProfile` 只有基础变量结构。为了服务 AI，后续建议扩展到内部 `AiVariableProfileV1`，不要直接污染现有 shared contract。

```ts
type AiVariableProfileV1 = {
  name: string;
  label?: string | null;
  type: "continuous" | "categorical" | "ordinal" | "boolean" | "date" | "datetime" | "string" | "unknown";
  role:
    | "subject_id"
    | "treatment"
    | "visit"
    | "population"
    | "parameter"
    | "analysis_value"
    | "baseline"
    | "change_from_baseline"
    | "event_term"
    | "event_group"
    | "event_severity"
    | "time_to_event"
    | "censor"
    | "covariate"
    | "custom";
  missing: { n: number; pct: number };
  unique_count: number;
  levels?: AiLevelsProfileV1;
  summary?: AiNumericSummaryV1;
  examples: string[];
  related_variables?: Record<string, string>;
  warnings?: string[];
};
```

levels 必须可截断：

```ts
type AiLevelsProfileV1 = {
  total: number;
  shown: number;
  values: Array<{ value: string; label?: string; n?: number; order?: number }>;
  truncated: boolean;
};
```

数值变量只给摘要：

```ts
type AiNumericSummaryV1 = {
  n: number;
  mean?: number;
  sd?: number;
  median?: number;
  q1?: number;
  q3?: number;
  min?: number;
  max?: number;
};
```

## 5. DSL 结合方式

AI 生成 DSL 不是一个“文本生成任务”，而是一个带验证的 composition pipeline。

### 5.1 输入组成

AI DSL composer 的输入建议包含五块：

```text
1. UserGoal
   用户自然语言目的、当前选择、约束、输出偏好

2. DatasetContextPackV1
   task scope 为主，必要时带 compact inventory

3. DslAuthoringContextV1
   当前支持的 engines、patterns、required slots、method registry、report item registry

4. SourceContextV1
   当前 Markdown source、active block、附近章节标题、已有 block ids

5. CompilerFeedbackV1
   上一次 AI draft 编译 diagnostics，若是 retry 流程则提供
```

### 5.2 DslAuthoringContextV1

这部分不应手写在 prompt 里，应从 Rust registry / wasm 暴露出来。

```yaml
dsl_authoring_context:
  engines:
    tableout:
      block_fence: tableout
      supported_kinds: [summary, contrast, listing, model]
      patterns:
        visitwise_efficacy_summary:
          kind: summary
          required_slots: [target, dataset, treatment]
          optional_slots: [population, visit, stats, report]
          examples:
            - |
              summary CHG by TRT01A
                pattern visitwise_efficacy_summary
                use ADEFF
                population EFFFL
                where PARAMCD = "FEV1"
                visit AVISIT = "Week 12"
                stats continuous=mean_sd,median_q1q3
                title "Change from Baseline in FEV1 at Week 12 by Treatment"
              end
    figureout:
      block_fence: figureout
      supported_kinds: [figure]
```

### 5.3 AI 输出合同：AiDslDraftV1

AI 必须输出结构化 draft。

```json
{
  "contract": "ai_dsl_draft.v1",
  "action": "create_block",
  "engine": "tableout",
  "block_id": "tbl-fev1-week12-change",
  "insert_after_heading": "Efficacy",
  "title": "Change from Baseline in FEV1 at Week 12 by Treatment",
  "description": "Summarizes Week 12 change from baseline for FEV1 by randomized treatment.",
  "dsl": "summary CHG by TRT01A\n  pattern visitwise_efficacy_summary\n  use ADEFF\n  population EFFFL\n  where PARAMCD = \"FEV1\"\n  visit AVISIT = \"Week 12\"\n  stats continuous=mean_sd,median_q1q3\n  title \"Change from Baseline in FEV1 at Week 12 by Treatment\"\nend",
  "assumptions": [
    "EFFFL is the efficacy population flag.",
    "AVISITN should be used for visit ordering in renderers."
  ],
  "data_dependencies": {
    "datasets": ["ADEFF"],
    "variables": ["CHG", "TRT01A", "EFFFL", "PARAMCD", "AVISIT", "AVISITN", "USUBJID"]
  },
  "validation_expectations": [
    "DSL compiles without error.",
    "Dataset ADEFF exists in DatasetRegistry.",
    "All referenced variables exist in ADEFF."
  ]
}
```

### 5.4 Patch 与验证流程

推荐流程：

```text
User goal
  -> build AiDslCompositionContextV1
  -> model returns AiDslDraftV1
  -> validate draft JSON schema
  -> apply draft to temporary Markdown source
  -> report-wasm.compile_report_json
  -> if diagnostics:
       feed CompilerFeedbackV1 back to model
       request corrected AiDslDraftV1
     else:
       show preview diff in Fabric
       user accepts patch
```

关键点：

- AI 不能直接静默改 source。
- AI 输出先进入 temporary draft。
- compiler 是第一道事实验证。
- plugin executor 是第二道数据执行验证。
- Clarion artifact 是第三道用户可读验证。

## 6. Rust-WASM 架构建议

### 6.1 前端 TypeScript 层职责

TypeScript 负责：

- 读取当前 UI 状态：active block、selection、用户输入。
- 从 `DatasetRegistry` 获取 profiles / dataset snapshot。
- 组织 AI 请求。
- 接收结构化 AI 输出。
- 做 source patch preview。
- 调用 wasm compiler 验证。

不建议 TypeScript 负责：

- DSL 语义规则的权威判断。
- pattern required slot 的私有副本。
- 统计粒度规则的长期维护。

### 6.2 Rust core 层职责

建议新增或扩展：

```text
crates/report-core/
  ai_context.rs
  authoring_context.rs

crates/tableout-core/
  ai_authoring.rs
  registry.rs

crates/figureout-core/
  ai_authoring.rs
  registry.rs
```

Rust 负责：

- 从 pattern registry 生成 `DslAuthoringContextV1`。
- 从 compile diagnostics 生成 `CompilerFeedbackV1`。
- 对 AI draft 中 DSL 进行 compile / validate。
- 生成 canonical diagnostics，不让 AI prompt 自己解释 DSL 合法性。

### 6.3 WASM facade

建议在 `report-wasm` 暴露：

```ts
build_report_authoring_context_json(request_json: string): string
validate_ai_dsl_draft_json(request_json: string): string
compile_ai_dsl_draft_json(request_json: string): string
```

其中 `build_report_authoring_context_json` 不需要 raw data，只需要：

```json
{
  "source": "...",
  "active_block_id": "tbl-xxx",
  "dataset_profiles": [...]
}
```

返回：

```json
{
  "contract": "ai_dsl_composition_context.v1",
  "source_context": {},
  "dsl_authoring_context": {},
  "compiler_context": {}
}
```

### 6.4 DatasetContextPack builder 放哪里

短期可以在 TypeScript 实现：

```text
apps/report-web/src/features/ai-context/
  datasetContextPack.ts
  dslCompositionContext.ts
  aiDslDraftSchema.ts
```

原因：

- 当前 dataset rows 在浏览器内。
- profileDataset 已在 TS。
- 迭代 UI 和 prompt 更快。

中期建议把 profile 统计逻辑下沉到 Rust-WASM：

```text
crates/report-shared/src/ai_context.rs
crates/report-wasm/src/ai_context.rs
```

原因：

- 类型推断、missing、levels、numeric summary 需要可测试、可复用。
- 后续 native sidecar / backend / browser 都应生成一致 context pack。
- AI context pack 应进入 audit package，保证同一次 AI 生成可回放。

## 7. 工具调用与上下文检索

不要每次把所有 context 塞进 prompt。更好的方式是让 AI 有工具可以查。

建议工具：

```ts
list_datasets(): DatasetInventory
get_dataset_context(dataset_name, mode, token_budget): DatasetContextPackV1
find_variables(query, dataset_names?): VariableSearchResult[]
get_dsl_authoring_context(engine, pattern?): DslAuthoringContextV1
validate_dsl_draft(draft): CompilerFeedbackV1
```

模型流程：

```text
用户说：做 Week 12 FEV1 summary
  -> AI 先调用 list_datasets
  -> 发现 ADEFF 可能相关
  -> 调用 get_dataset_context(ADEFF, task)
  -> 调用 get_dsl_authoring_context(tableout, visitwise_efficacy_summary)
  -> 输出 AiDslDraftV1
  -> 系统调用 validate_dsl_draft
  -> AI 修正或提交给用户确认
```

这比把全量 schema 放进 prompt 更稳定，也更省 token。

## 8. Prompt 组织建议

系统 prompt 应短而硬：

```text
You are Proofic DSL Composer.
Generate only AiDslDraftV1 JSON.
Use only datasets and variables present in DatasetContextPackV1.
If the requested analysis is impossible, return action="needs_clarification" with missing_requirements.
Never invent variable names, levels, methods, or datasets.
Prefer DSL patterns from DslAuthoringContextV1.
```

用户目标单独放：

```yaml
user_goal:
  text: "做 Week 12 FEV1 change by treatment"
  preferred_output: table
  language: zh-CN
```

上下文按合同放，不混在自然语言里：

```yaml
dataset_context_pack: ...
dsl_authoring_context: ...
source_context: ...
```

输出 schema 强约束：

```json
{
  "contract": "ai_dsl_draft.v1",
  "action": "create_block | replace_block | needs_clarification",
  "dsl": "string",
  "title": "string",
  "description": "string",
  "assumptions": ["string"],
  "missing_requirements": ["string"],
  "data_dependencies": {
    "datasets": ["string"],
    "variables": ["string"]
  }
}
```

## 9. 标题、描述和报告文字生成

AI 不应只生成 DSL，还应生成周边报告信息。

建议输出：

```yaml
report_text:
  heading: Efficacy
  title: Change from Baseline in FEV1 at Week 12 by Treatment
  description: >
    This table summarizes change from baseline in FEV1 at Week 12
    for subjects in the efficacy population.
  footnotes:
    - Population: EFFFL = Y.
    - Visit order follows AVISITN.
```

这些内容进入 Markdown source 时可以变成：

````markdown
## Efficacy

This table summarizes change from baseline in FEV1 at Week 12 for subjects in the efficacy population.

```{tableout #tbl-fev1-week12-change}
summary CHG by TRT01A
  pattern visitwise_efficacy_summary
  use ADEFF
  population EFFFL
  where PARAMCD = "FEV1"
  visit AVISIT = "Week 12"
  stats continuous=mean_sd,median_q1q3
  title "Change from Baseline in FEV1 at Week 12 by Treatment"
end
```
````

标题生成也必须受数据约束：

- 标题中出现的 endpoint 必须来自 `PARAM` / `PARAMCD` / 用户目的。
- 标题中出现的 timepoint 必须来自 visit level。
- 标题中出现的 population 必须来自 population flag。
- 如果不确定，应写入 `assumptions` 或 `missing_requirements`，不要直接编造。

## 10. Evaluation 与安全栏

AI DSL composer 必须有自动评估。

建议测试集：

```text
fixtures/ai-dsl-composer/
  summary_week12_fev1.yaml
  ae_incidence_by_soc_pt.yaml
  listing_protocol_deviation.yaml
  km_curve_pfs.yaml
  invalid_missing_dataset.yaml
  invalid_ambiguous_endpoint.yaml
```

每个 fixture 包含：

```yaml
user_goal: ...
dataset_context_pack: ...
expected:
  must_reference_datasets: [...]
  must_reference_variables: [...]
  must_include_filters: [...]
  must_compile: true
  forbidden_variables: [...]
```

验证项：

- JSON schema valid。
- DSL compile 无 error。
- 不引用不存在 dataset。
- 不引用不存在变量。
- 对 event-level / longitudinal dataset 没有明显粒度错误。
- diagnostics 可以被 AI retry 修复。

安全栏：

- AI draft 默认不自动应用，先展示 diff。
- 用户确认后才 patch source。
- 每次 AI draft 记录：
  - model / prompt version
  - context pack hash
  - source snapshot hash
  - draft JSON
  - compile diagnostics
  - user accept/reject

这部分后续应进入 audit package。

## 11. 实施路线

### Phase 1：只读 AI Context Pack

目标：

- `/datasets` 页面新增 `AI Context` tab。
- 可以查看当前 dataset 的 `focused` YAML。
- 可以复制 compact inventory。
- 不接模型，不生成 DSL。

落点：

```text
apps/report-web/src/features/ai-context/datasetContextPack.ts
apps/report-web/src/features/data-workspace/DatasetsPage.tsx
```

验收：

- context pack 不包含 raw rows。
- levels 超过阈值会截断。
- continuous 变量只给 summary。
- 每个 dataset 有 grain/key/warnings。

### Phase 2：AI DSL Draft schema 与本地验证

目标：

- 定义 `AiDslDraftV1` TypeScript schema。
- Mock 一个 AI draft，前端可 apply 到 temporary source。
- 调 `report-wasm.compile_report_json` 验证。

落点：

```text
apps/report-web/src/features/ai-context/aiDslDraft.ts
apps/report-web/src/features/fabric-workspace/
```

验收：

- draft 无法绕过 schema。
- compile error 能回显到 draft panel。
- 用户确认前不改 Markdown source。

### Phase 3：接入真实模型

目标：

- 增加 AI request builder。
- 输入 `UserGoal + DatasetContextPack + DslAuthoringContext + SourceContext`。
- 输出 `AiDslDraftV1`。
- 支持一次 compiler feedback retry。

验收：

- 模型不能引用 context 外变量。
- 输出 DSL 能 compile。
- retry 能修复常见语法问题。

### Phase 4：Rust-WASM Authoring Context

目标：

- Rust 统一生成 pattern / method / report item authoring context。
- WASM 暴露 `build_report_authoring_context_json`。
- 前端不再手写 DSL pattern prompt。

验收：

- TableOut / FigureOut registry 改动后，AI authoring context 自动更新。
- AI examples 来自 registry。

### Phase 5：Audit 与评估体系

目标：

- AI context pack hash 进入 report run / audit package。
- fixtures 固定 AI DSL generation 行为。
- 增加 regression eval。

验收：

- 每个 AI 生成结果可追踪上下文。
- 新增 pattern 不破坏旧 AI generation fixture。

## 12. 不做的事

当前阶段明确不做：

- 不把 raw dataset 全量塞给 AI。
- 不让 AI 直接执行统计。
- 不让 AI 直接改 source 而不走 diff/confirm。
- 不让 prompt 里手写一份长期维护的 DSL 语法副本。
- 不让 AI 自己判断 DSL 合法性，必须调用 compiler。
- 不为了兼容旧 Svelte workbench 设计上下文。

## 13. 关键结论

Proofic 的 AI 自动化主线应该是：

```text
DatasetRegistry
  -> DatasetContextPackV1
Pattern/Method Registry
  -> DslAuthoringContextV1
Markdown source + active block
  -> SourceContextV1
User purpose
  -> AiDslCompositionContextV1
AI structured output
  -> AiDslDraftV1
Rust-WASM compiler
  -> diagnostics / canonical validation
User confirmation
  -> source patch
Clarion
  -> artifact review
Audit
  -> replayable AI provenance
```

这套设计把 AI 放在“上下文整合与草稿生成”的位置，把事实验证交给 DatasetRegistry、Rust-WASM compiler 和 plugin executor。这样既能充分利用 AI 的语义组合能力，又不会让它成为不可验证的统计黑盒。
