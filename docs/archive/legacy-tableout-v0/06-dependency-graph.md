# 依赖图与借鉴总结

## 目标

这份文档把第一版实施顺序和文档之间的依赖关系明确下来，并把 `docs-Reference` 中值得继承的结构性经验吸收进新体系。

## 从旧文档借鉴到的新原则

### 值得借鉴的地方

1. `Intent -> Execution -> Result -> Binding -> Shell -> Render` 这条主链是对的
2. `Dataset Semantic Profile` 与 `Authoring Policy` 分层是对的
3. `Cell provenance` 必须是第一类对象
4. `Summary / Contrast / Model` 共享同一条执行与预览总线是对的
5. 插件应只负责计算，不应接管渲染
6. `Workbench` 应拆成共享 runtime、grammar helper、store 和 surface 壳层

### 需要警惕的地方

1. grammar 数量容易膨胀，第一版必须收束主线
2. 前端容易把领域推断继续留在页面壳里，必须强制下沉
3. `Pro` 和 Archive 容易变成旁路复杂度，必须后置
4. 过细的 contract 如果没有实施顺序，会变成文档上的完整、实现上的分散
5. 大组件很容易回流复杂度，必须有预算和边界测试

## 文档依赖图

```mermaid
flowchart LR
    A["00-overview\n总纲"] --> B["05-roadmap\n实施路线图"]
    A --> C["06-dependency-graph\n依赖图与借鉴总结"]
    A --> D["07-code-map\n代码目录落点"]
    A --> E["10-architecture\n系统架构"]

    B --> E
    C --> E
    D --> E
    E --> F["20-grammar\n制表 grammar"]
    F --> G["25-statistical-policy\n统计策略层"]
    G --> H["30-output-contract\n输出与版式合同"]
    H --> I["35-cell-provenance-contract\nCell Provenance"]
    I --> J["80-audit-package\n审计包与回放协议"]
    E --> K["40-folder-layout\n前后端目录拆分原则"]
    K --> L["50-testing-governance\n测试与回归治理"]
    K --> M["60-metadata-governance\n元数据与术语治理"]
    K --> N["70-plugin-lifecycle\n插件生命周期"]
    K --> O["90-security-compliance\n安全与合规预留"]
```

## 依赖分层说明

### Phase 0 合同层

先定：

- 数据语义
- grammar
- 统计策略
- 输出合同
- provenance
- 审计包

### Phase 1 入口层

再通：

- 数据集导入
- 语义理解
- 意图层
- 策略层

### Phase 2 编译与闭环层

再通：

- 编译
- execution
- binding
- HTML preview
- provenance click

### Phase 3 插件层

再通：

- 内建插件
- 结果归一化
- 审计记录

### Phase 4 格式层

再补：

- ASCII
- DOCX
- RTF

### Phase 5 扩展层

最后再扩：

- Hierarchy / Transition
- Record
- Evaluation / Scenario

## 依赖关系的硬规则

1. 代码目录必须先跟合同层对齐，再跟 UI 对齐
2. `policy` 不能散落在 authoring 页面里
3. `provenance` 必须独立于 `audit`
4. `plugin` 必须依附统一结果通道
5. `grammar` 不能先于 `strategy` 和 `binding` 单独扩张

