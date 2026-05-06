# 图、表、文字与混排报告的一体化架构设计

## 目标

这份文档回答一个会影响产品边界的关键问题：

- TableOut 未来是继续做“表系统”
- 还是升级成“图表文报告系统”
- 图 DSL、表 DSL、文字描述、混排页面、交互编辑应该怎样分层

本文给出推荐答案、备选方案比较，以及 DSL / IR / 编辑器的落点。

## 一句话结论

不建议把“图”和“表”粗暴拼成一个超大 DSL，也不建议把图系统完全拆成一个独立产品后靠识别路由。

最稳的用户侧形态应以 Quarto / R Markdown 为主要参考：

```text
Markdown report source
  + fenced executable table blocks
  + fenced executable figure blocks
  + 普通 Markdown 文字、标题、列表、引用
```

内部架构仍然是：

```text
报告编排层
  -> 表引擎
  -> 图引擎
  -> 叙事/动态文本引擎
```

也就是：

- 上层有一个统一的 `report composition` 层
- 下层有独立但风格一致的 `table engine` 和 `chart engine`
- 两者共享数据语义、审计、模板、交互协议
- 普通文字由 Markdown 承接，内部解析成 report text node
- 只有需要动态取数、模板化、审计回放的叙事，才进入 narrative engine

这意味着未来的产品应该是：

- 一个项目
- 一套报告系统
- 多个 block 引擎
- 一个 Markdown-first 的 report source

而不是：

- 一个超级单体 DSL
- 或者两个完全独立的产品再临时拼接

## 1. 先把问题拆开

你现在问的，其实是四个不同层次的问题：

1. 图和表是不是同一个领域
2. 图和表是不是同一个 DSL
3. 图表混排是不是同一个编译系统
4. 编辑器是不是一个界面还是多个界面

这四个问题的答案不应一样。

## 1.1 图和表是同一份报告领域

从临床研究和临床试验的实际交付物看：

- Table
- Figure
- Listing
- 标题
- 脚注
- 叙事结论

本来就属于同一个 TFL / CSR / study report 体系。

所以从产品层看，它们属于同一个大领域。

## 1.2 图和表不是同一种表达语义

表关注：

- 行列结构
- 描述和推断结果
- cell provenance

图关注：

- mark
- encoding
- scale
- series
- annotation

两者底层表达差异非常大，不适合强行用同一套 block 内部 DSL 表达。

## 1.3 混排必须是同一个编排系统

因为用户最终要的不是孤立图或孤立表，而是：

- 图文混排
- 表图标题统一
- 脚注统一
- 章节组织
- 跨块引用
- 导出为完整报告

所以编排层必须统一。

## 1.4 编辑器应是一个 Markdown 报告工作台，多种 block 编辑器

从用户体验看，应是一个报告工作台。

但 block 内部编辑不应完全统一：

- 表 block 打开表编辑器
- 图 block 打开图编辑器
- 普通文字直接在 Markdown 编辑器中编辑
- 动态叙事 block 打开 narrative editor
- 报告页负责预览、索引、批注、引用、章节结构

## 2. 不同方案比较

## 2.1 方案 A：一个超大统一 DSL

例如一套语言里同时写：

- summary / contrast / model / listing
- line / bar / boxplot / kmplot
- section / paragraph / caption / footnote

优点：

- 表面上统一
- 单一 parser

缺点：

- 语言会迅速膨胀
- 图和表的低层概念冲突很大
- 编辑器难以清晰分块
- 实现复杂度暴涨
- AI 更容易生成“语法对、语义乱”的块

结论：

- 不推荐

## 2.2 方案 B：表 DSL 和图 DSL 独立，靠识别路由

例如：

- 系统看到是表就交给 table engine
- 看到是图就交给 chart engine

优点：

- 引擎完全解耦

缺点：

- 识别规则不稳
- 用户和 AI 不知道该写哪种入口
- 混排层没有正式对象
- 标题、脚注、叙事、导出都需要额外补胶水层

结论：

- 不推荐靠“识别后路由”作为主架构

## 2.3 方案 C：表 DSL 与图 DSL 平铺拼接

例如一个文档里混着：

```text
summary ...
end

chart ...
end
```

优点：

- 比超大统一 DSL 简单
- 比识别路由显式

缺点：

- 仍然缺少 report/page/section 层
- 文本块、标题、caption、交叉引用没有正式位置
- 最终还是只能算“多 block 文档”，不是报告系统

结论：

- 可作为早期过渡，但不是最终形态

## 2.4 方案 D：自定义报告编排 DSL + 多 block 引擎

例如：

```text
report csr_14_2
  section "Primary Efficacy"

  table primary_week12
    ...
  end

  chart primary_profile
    ...
  end

  text primary_narrative
    ...
  end
end
```

优点：

- 上下层职责清晰
- 图、表、文都能作为正式 block
- 适合交互式工作台
- 适合批量模板和整包导出
- 适合审计和回放

缺点：

- 初期设计复杂度比纯表系统高
- 需要新增 composition IR

结论：

- 不作为用户侧首选
- 可作为内部 IR 的概念参考

## 2.5 方案 E：Markdown-first Report Source + fenced block 引擎

例如：

````markdown
# Primary Efficacy

The primary endpoint was analyzed at Week 12.

```{tableout #tbl-primary-week12 cache=true}
contrast CHG by TRT01A
  pattern change_from_baseline_contrast
  use ADEFF
  population EFFFL
  visit AVISIT = "Week 12"
  compare all_vs_control reference "Placebo"
  effect difference
  method ancova
  adjust BASE
  report estimate,ci95,p_value
  layout descriptive_plus_inference
  title "Change from Baseline at Week 12"
end
```

Figure @fig-primary-profile shows the mean profile over time.

```{figureout #fig-primary-profile}
figure AVAL by AVISIT
  pattern mean_profile_plot
  use ADEFF
  population EFFFL
  series TRT01A
  color TRT01A
  layer line
  layer ribbon se
  title "Mean Profile Over Time"
end
```
````

优点：

- AI 可以整篇撰写和局部改写
- 人可以直接读懂报告正文
- 表、图仍然按 block 独立编译和交互编辑
- Markdown AST 天然提供 heading、paragraph、list、quote 等 text block
- 能借鉴 Quarto / R Markdown / Pandoc 的成熟交付模型
- cross reference、caption、导出、批注都有清晰锚点

缺点：

- 需要实现 Markdown AST 到 ReportDocument IR 的转换
- 需要定义 fenced block 的 metadata 边界

结论：

- 推荐作为用户侧主形态

## 3. 推荐目标：从 TableOut 升级为 Markdown-first Report Composition System

推荐定位不是“另起一个图项目”，而是：

- TableOut 继续作为表引擎核心
- 在同一项目内增加 chart engine 和 composition layer
- 逐步升级成 Markdown-first report-oriented system

从产品命名上，将来可以：

- TableOut 作为核心引擎名保留
- 上层产品另有 report/workbench 名称

但从工程上建议同一仓库、同一主链。

## 4. 推荐的分层架构

## 4.1 第一层：Project / Study Layer

承接：

- study metadata
- dataset registry
- terminology
- template package
- export policy

这是项目级上下文。

## 4.2 第二层：Report Composition Layer

承接：

- Markdown report source
- Markdown AST
- ReportDocument IR
- section / page / block tree
- block 排序
- 标题、caption、footnote、cross reference
- mixed layout
- 导出编排

这是你未来真正做“图表文混排”的地方。

## 4.3 第三层：Block Engine Layer

包括：

- table engine
- chart engine
- narrative engine
- listing engine

其中：

- table / figure / listing 通过 fenced executable block 进入引擎
- 普通文字由 Markdown AST 直接进入 report IR
- narrative engine 只处理动态叙事和模板化文字

## 4.4 第四层：Execution / Render Layer

承接：

- query / stat execution
- layout render
- HTML / DOCX / PPTX / PDF / XLSX export
- audit package

## 5. 推荐的 DSL 体系

这里最重要的一点是：

- Markdown 是最上层 report source
- fenced executable block 是表、图、listing、动态叙事的入口
- 每类 executable block 内部有自己的专用 DSL

## 5.1 Markdown Report Source

负责：

- 标题
- 段落
- 列表
- 普通说明文字
- block 顺序
- cross reference
- 内联引用
- fenced executable block 的位置

它不负责图和表内部的低层语义。

## 5.2 Fenced Block Header

负责：

- block id
- cache / run policy
- output placement
- review status
- dependency hint

它不负责表图本身的领域语义。

推荐：

````markdown
```{tableout #tbl-primary-week12 cache=true}
...
```
````

不推荐：

````markdown
```tableout
id: tbl-primary-week12
pattern: change_from_baseline_contrast
use: ADEFF
population: EFFFL
title: Change from Baseline at Week 12
---
...
```
````

原因是 `pattern / use / population / title` 已经属于 block 内 DSL。如果同时出现在 header 和 DSL，会造成两套真相。

边界原则：

```text
fence header 只放文档运行与块管理信息
block 内 DSL 只放表/图本身的语义
```

## 5.3 Table DSL

继续负责：

- summary
- contrast
- model
- listing

例如：

````markdown
```{tableout #tbl-primary-week12 cache=true}
contrast CHG by TRT01A
  pattern change_from_baseline_contrast
  use ADEFF
  population EFFFL
  visit AVISIT = "Week 12"
  compare all_vs_control reference "Placebo"
  effect difference
  method ancova
  adjust BASE
  report estimate,ci95,p_value
  layout descriptive_plus_inference
  title "Change from Baseline at Week 12"
end
```
````

## 5.4 Figure DSL

单独负责：

- figure kind
- mark
- axis / encoding
- grouping / faceting
- summary statistic
- smoothing / error bar / CI band
- annotation / threshold line

Figure DSL 不建议完整复刻 ggplot2，也不建议完全从零做任意图形语言。

推荐路线：

```text
临床图型 pattern-first
+ 少量 ggplot-like encoding / layer 概念
```

原因：

- AI 熟悉 ggplot 的 layer / mapping 思想
- 临床交付图型高度重复，适合 pattern-first
- 完整 ggplot 语法会把系统推向通用绘图库，而不是临床报告 grammar

## 5.5 Narrative DSL

只负责动态叙事，不负责普通正文。

适用场景：

- 动态文本
- 从图/表引用数值
- conclusion / interpretation 模板
- 审计可回放的自动结论

例如：

```text
narrative primary_conclusion
  template "At Week 12, {table.primary_week12.estimate} ..."
end
```

## 6. 推荐的 Report Source 形态

推荐 Markdown-first，而不是自定义 report DSL 作为用户主要输入。

例如：

````markdown
# Primary Efficacy

The primary endpoint was summarized by treatment group.

```{tableout #tbl-primary-week12}
contrast CHG by TRT01A
  pattern change_from_baseline_contrast
  use ADEFF
  population EFFFL
  visit AVISIT = "Week 12"
  compare all_vs_control reference "Placebo"
  effect difference
  method ancova
  adjust BASE
  report estimate,ci95,p_value
  layout descriptive_plus_inference
  title "Change from Baseline at Week 12"
end
```

Figure @fig-primary-profile displays the endpoint trajectory.

```{figureout #fig-primary-profile}
figure AVAL by AVISIT
  pattern mean_profile_plot
  use ADEFF
  population EFFFL
  series TRT01A
  color TRT01A
  layer line
  layer ribbon se
  title "Mean Profile Over Time"
end
```
````

内部解析后仍然可以形成 block tree：

```text
Markdown AST
  -> Heading
  -> Paragraph
  -> ExecutableBlock(tableout)
  -> Paragraph
  -> ExecutableBlock(figureout)
```

但这个 block tree 是内部 IR，不要求用户写成自定义 report DSL。

## 7. Chart DSL 不应只是 Table DSL 的变体

图和表虽然共享上层项目语义，但图 DSL 应独立设计。

原因：

- 图的核心对象不是 row/column，而是 mark/encoding
- 图需要 axis scale、legend、tooltip、annotation、series
- 图的交互修改逻辑也不同

所以推荐：

- 表和图共享 `use / population / visit / where / pattern / title`
- 但不共享 block 内部核心语法

也就是：

```text
共享外层领域槽位
+ 各自独立内部表达
```

## 8. Figure DSL 推荐最小结构

Figure DSL v1 不应一开始做成完整 Vega 或 ggplot 克隆。

它应优先围绕临床高频图型做 pattern-first 设计。

例如：

- `mean_profile_plot`
- `km_curve`
- `forest_plot`
- `waterfall_plot`
- `boxplot_by_visit`
- `shift_plot`
- `response_rate_plot`

推荐最小结构：

```tdsl
figure AVAL by AVISIT
  pattern mean_profile_plot
  use ADEFF
  population EFFFL
  group TRT01A
  stat mean_se
  layout line_with_errorbar
  title "Mean Profile Over Time"
end
```

这里：

- `pattern`
  对应图意图
- `layout`
  对应图投影/样式 preset
- `group`
  对应 series / color
- `stat`
  对应图上展示的汇总统计

高级图可以逐步开放有限 layer：

```tdsl
figure CHG by AVISIT
  pattern mean_profile_plot
  use ADEFF
  population EFFFL
  group TRT01A
  stat mean_ci
  layer line
  layer point
  layer errorbar ci95
  facet PARAM
  title "Change from Baseline by Visit"
end
```

这不是复刻 ggplot2，而是借鉴其 layer / mapping 思想，同时保持临床图型受控。

## 9. 混排层应该怎么管标题、caption、脚注、描述

不要把这些全塞进 table/figure block，也不要全塞进 fenced header。

应分层：

## 9.1 block 自带 title

每个表、图可以自带内部标题。

例如：

- 表标题
- 图标题

## 9.2 report 层管理 caption 和编号

例如：

- `Table 14.2.1`
- `Figure 14.2.3`
- `Listing 16.2.7`

这类编号不应完全由 block 自己决定。

应由 report composition layer 统一编排。

## 9.3 footnote 分两类

- block footnote
- report section footnote

这两类都应是正式对象。

## 9.4 narrative 应能引用 block 结果

例如：

- 文本引用表中的估计值
- 文本引用图中的峰值时间点
- 文本引用某个 decision conclusion

这要求 report 层支持稳定引用路径。

## 9.5 普通文字不需要 text block

普通报告文字就是 Markdown paragraph。

内部可以解析成 `ReportTextNode`，但用户不需要写：

```text
text ...
end
```

只有动态叙事、模板化结论、需要审计回放的自动文字，才需要 fenced narrative block。

## 10. 交互编辑应该怎么做

推荐不是一个“大表单”，而是：

## 10.1 报告工作台

负责：

- Markdown outline / block index
- section/page 组织
- block 定位
- 选择当前 block
- 预览整页混排效果

## 10.2 block 专用编辑器

### 表编辑器

打开当前 table DSL 和 pattern editor。

### 图编辑器

打开当前 chart DSL 和 pattern editor。

### 文本编辑器

普通文字直接在 Markdown 编辑器里改。

动态叙事才打开 narrative DSL、模板变量引用和预览。

## 10.3 统一预览区

统一预览整页：

- 表
- 图
- 文本
- 标题
- 编号
- 脚注

这样用户不是在孤立编辑图或表，而是在编辑报告块。

## 11. 交互联动应该怎么做

如果未来你对“展示、交互修改”等有要求，建议从一开始统一 block interaction protocol。

例如：

- 点击图上的 line/point
  可以高亮相关 table row
- 点击表中的 subgroup row
  可以高亮相关 forest plot item
- 点击 narrative 中的引用
  可以跳到源图表

这要求：

- 图和表共享 block id
- 共享 semantic unit id
- 共享 provenance / audit ref

因此，混排层不能只是“把 HTML 拼一起”。

## 12. 推荐的 IR 体系

用户侧是 Markdown-first，但内部仍应分两层 IR：

## 12.1 Report Composition IR

负责：

- Markdown source map
- Markdown AST node mapping
- report tree
- sections
- blocks
- ordering
- captions
- references
- layout groups

## 12.2 Block Canonical IR

包括：

- `CanonicalTable`
- `CanonicalChart`
- `CanonicalNarrative`

也就是说，未来不是一个超级 `CanonicalArtifact` 塞所有东西，而是：

```text
ReportDocument
  -> ReportBlock[]
      -> TableBlock(CanonicalTable)
      -> ChartBlock(CanonicalChart)
      -> MarkdownTextNode
      -> NarrativeBlock(CanonicalNarrative)
```

## 13. 推荐的数据结构方向

## 13.1 ReportDocument

```rust
pub struct ReportDocument {
    pub report_id: String,
    pub source_format: ReportSourceFormat,
    pub title: Option<String>,
    pub sections: Vec<ReportSection>,
    pub blocks: Vec<ReportBlock>,
    pub numbering_policy: NumberingPolicy,
    pub shared_footnotes: Vec<ReportFootnote>,
}
```

其中 `source_format` 第一版应是：

```rust
pub enum ReportSourceFormat {
    Markdown,
}
```

## 13.2 ReportSection

```rust
pub struct ReportSection {
    pub section_id: String,
    pub title: String,
    pub blocks: Vec<ReportBlock>,
    pub layout: SectionLayoutSpec,
}
```

## 13.3 ReportBlock

```rust
pub enum ReportBlock {
    Table(TableReportBlock),
    Chart(ChartReportBlock),
    MarkdownText(MarkdownTextBlock),
    Narrative(NarrativeReportBlock),
    Group(BlockGroup),
}
```

## 13.4 TableReportBlock / ChartReportBlock / MarkdownTextBlock / NarrativeReportBlock

```rust
pub struct TableReportBlock {
    pub block_id: String,
    pub source_range: SourceRange,
    pub caption: Option<String>,
    pub canonical_table: CanonicalTable,
}

pub struct ChartReportBlock {
    pub block_id: String,
    pub source_range: SourceRange,
    pub caption: Option<String>,
    pub canonical_chart: CanonicalChart,
}

pub struct MarkdownTextBlock {
    pub block_id: String,
    pub source_range: SourceRange,
    pub markdown: String,
}

pub struct NarrativeReportBlock {
    pub block_id: String,
    pub source_range: SourceRange,
    pub canonical_narrative: CanonicalNarrative,
}
```

`source_range` 是交互编辑、批注和 AI 局部改写的关键。

## 13.5 Block Index

报告编译后应生成 block index：

```rust
pub struct ReportBlockIndexEntry {
    pub block_id: String,
    pub engine_kind: ReportBlockEngineKind,
    pub source_range: SourceRange,
    pub dependencies: Vec<String>,
    pub artifact_refs: Vec<String>,
    pub diagnostics: Vec<String>,
}
```

用途：

- 点击预览定位 Markdown fenced block
- 点击 fenced block 打开专用 editor
- AI 修改后按 block id 对齐旧输出
- 批注 anchor 稳定重连

## 14. 批注、索引、审计与导出

## 14.1 批注不应污染 Markdown 主文档

交互式批注、备注、review comment 建议存在 sidecar annotation store。

不要默认直接写回 Markdown 正文。

原因：

- Markdown 是可审、可版本化、可 AI 改写的报告源
- 批注是协作层，生命周期不同
- 有些批注不应进入正式导出

推荐 anchor 分三类：

```text
source anchor:
  markdown document id + source range

block anchor:
  block id + optional field path

artifact anchor:
  block id + artifact element id
  例如 table cell id / chart mark id / caption id
```

这样可以支持：

- 对一段 Markdown 文字批注
- 对一个 executable block 批注
- 对某个 table cell 批注
- 对某个 figure mark / line / legend 批注
- DSL 改写后尽量重新锚定

## 14.2 审计与导出

如果将来要做到临床交付级别，报告层必须有自己的 audit package。

不只是：

- 这张表怎么来的

还要能回答：

- 这份 report 由哪些 block 组成
- block 顺序如何
- block 编号如何生成
- Markdown source 对应哪次编译
- narrative / inline reference 引用了哪些表图结果
- 最终导出版本对应哪次编译

因此建议审计分三层：

- report-level audit
- block-level audit
- cell/mark-level provenance

## 15. 最推荐的落地路线

## 15.1 当前阶段不要直接做完整 report system

当前最先该做的仍然是：

- Table DSL v1
- Canonical Table IR
- Pattern registry

因为表引擎还没完全收稳。

## 15.2 但现在就要预留 report layer

现在就应冻结原则：

- 未来会有 Markdown-first `report composition`
- chart engine 是同一项目内的 sibling engine
- 普通文字由 Markdown 承接
- narrative engine 只处理动态叙事
- 批注和备注走 sidecar annotation store

## 15.3 下一步先做 Markdown fenced block 过渡形态

可先实现：

````markdown
```{tableout #tbl-id}
...
```

```{figureout #fig-id}
...
```
````

让 parser 和 workbench 支持：

- Markdown AST
- executable block extraction
- block index
- source range
- table / figure block routing

但在 IR 和目录设计上，应按 report layer 预留，而不是把它当最终形态。

## 15.4 再逐步升级 report composition 能力

后续再增加：

- cross reference resolution
- numbering policy
- caption policy
- report-level footnote
- side-by-side layout group
- whole-report export

## 16. 最终建议

如果直接回答你的几个选项，我的建议是：

1. 不建议做成一个超大的单体 DSL。
2. 不建议把图系统拆成完全独立项目后靠识别路由。
3. 不建议只是把图 DSL 和表 DSL 平铺拼接然后就停下。
4. 最推荐的是：
   以 Markdown 为 report source；
   用 fenced executable block 接入 table / figure / narrative 引擎；
   内部生成统一 `ReportDocument IR`。

所以战略判断应是：

```text
同一项目
  + 多引擎
  + Markdown-first report source
  + fenced executable blocks
  + 各自 block DSL
  + 共享审计与交互协议
```

这条路线最符合你对：

- 图表标题
- 图文混排
- 文字描述
- 交互修改
- 统一展示
- 后续市场竞争力

这些要求。
