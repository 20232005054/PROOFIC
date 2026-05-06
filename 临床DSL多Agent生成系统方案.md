好的！我来为你展开一个完整的、可落地的实施方案。这是一个企业级的多Agent系统，我会从架构到实现细节全面规划。

让我创建一个完整的项目方案文档：

我直接为你详细展开方案：

## 临床DSL多Agent生成系统 - 完整实施方案

---

## 一、项目架构总览

### 1.1 系统分层架构

```
┌─────────────────────────────────────────────────────────┐
│                    前端层 (Frontend)                      │
│  React + Monaco Editor + Ant Design                     │
│  - SAP文档上传界面                                        │
│  - DSL代码编辑器（语法高亮、自动补全）                      │
│  - 实时预览面板                                           │
│  - 审核工作台                                             │
└─────────────────────────────────────────────────────────┘
                          ↓ HTTP/WebSocket
┌─────────────────────────────────────────────────────────┐
│                   API网关层 (Gateway)                     │
│  FastAPI + WebSocket                                    │
│  - 请求路由                                               │
│  - 认证授权                                               │
│  - 流式响应                                               │
└─────────────────────────────────────────────────────────┘
                          ↓
┌─────────────────────────────────────────────────────────┐
│              编排层 (Orchestration Layer)                │
│  LangGraph State Machine                                │
│  - Agent流程编排                                          │
│  - 状态管理                                               │
│  - 错误处理与重试                                         │
│  - 人工介入点管理                                         │
└─────────────────────────────────────────────────────────┘
                          ↓
┌─────────────────────────────────────────────────────────┐
│                Agent层 (Agent Layer)                     │
│  ┌──────────────┐  ┌──────────────┐  ┌──────────────┐  │
│  │文档理解Agent  │  │语义映射Agent  │  │DSL生成Agent  │  │
│  │Document      │  │Semantic      │  │DSL          │  │
│  │Understanding │  │Mapping       │  │Generation   │  │
│  └──────────────┘  └──────────────┘  └──────────────┘  │
│  ┌──────────────┐  ┌──────────────┐  ┌──────────────┐  │
│  │验证Agent     │  │优化Agent     │  │审核Agent     │  │
│  │Validation    │  │Optimization  │  │Review       │  │
│  └──────────────┘  └──────────────┘  └──────────────┘  │
└─────────────────────────────────────────────────────────┘
                          ↓
┌─────────────────────────────────────────────────────────┐
│                工具层 (Tool Layer)                        │
│  ┌──────────────┐  ┌──────────────┐  ┌──────────────┐  │
│  │DSL Parser    │  │知识库检索     │  │数据字典      │  │
│  │(ANTLR4)      │  │(RAG)         │  │(CDISC)      │  │
│  └──────────────┘  └──────────────┘  └──────────────┘  │
│  ┌──────────────┐  ┌──────────────┐  ┌──────────────┐  │
│  │Pattern匹配   │  │验证引擎      │  │渲染引擎      │  │
│  │Engine        │  │Validator     │  │Renderer     │  │
│  └──────────────┘  └──────────────┘  └──────────────┘  │
└─────────────────────────────────────────────────────────┘
                          ↓
┌─────────────────────────────────────────────────────────┐
│              数据与知识层 (Data & Knowledge)              │
│  ┌──────────────┐  ┌──────────────┐  ┌──────────────┐  │
│  │PostgreSQL    │  │Weaviate      │  │Redis         │  │
│  │(结构化数据)   │  │(向量知识库)   │  │(缓存/队列)   │  │
│  └──────────────┘  └──────────────┘  └──────────────┘  │
└─────────────────────────────────────────────────────────┘
                          ↓
┌─────────────────────────────────────────────────────────┐
│              监控与可观测层 (Observability)               │
│  LangSmith + Prometheus + Grafana                       │
│  - Agent执行追踪                                          │
│  - 性能监控                                               │
│  - 错误告警                                               │
└─────────────────────────────────────────────────────────┘
```

### 1.2 技术栈详细说明

| 层级 | 技术选型 | 版本 | 用途 |
|------|---------|------|------|
| **前端** | React | 18.x | UI框架 |
| | Monaco Editor | latest | DSL代码编辑器 |
| | Ant Design | 5.x | UI组件库 |
| | TanStack Query | 5.x | 数据获取与缓存 |
| | Zustand | 4.x | 状态管理 |
| **后端** | Python | 3.11+ | 主语言 |
| | FastAPI | 0.109+ | Web框架 |
| | LangGraph | 0.0.40+ | Agent编排 |
| | LangChain | 0.1.x | LLM工具链 |
| | Pydantic | 2.x | 数据验证 |
| **LLM** | QWEN Max | latest | 主力模型 |
| | DashScope SDK | latest | 通义千问API |
| **数据库** | PostgreSQL | 15+ | 关系数据 |
| | Weaviate | 1.23+ | 向量数据库 |
| | Redis | 7.x | 缓存/消息队列 |
| **解析** | ANTLR4 | 4.13 | DSL语法解析 |
| | pyparsing | 3.x | 辅助解析 |
| **监控** | LangSmith | latest | LLM追踪 |
| | Prometheus | latest | 指标收集 |
| | Grafana | latest | 可视化 |

---

## 二、项目目录结构

```
clinical-dsl-generator/
├── backend/                          # 后端服务
│   ├── app/
│   │   ├── __init__.py
│   │   ├── main.py                   # FastAPI入口
│   │   ├── config.py                 # 配置管理
│   │   │
│   │   ├── agents/                   # Agent实现
│   │   │   ├── __init__.py
│   │   │   ├── base.py               # Agent基类
│   │   │   ├── document_understanding.py
│   │   │   ├── semantic_mapping.py
│   │   │   ├── dsl_generation.py
│   │   │   ├── validation.py
│   │   │   ├── optimization.py
│   │   │   └── review.py
│   │   │
│   │   ├── orchestration/            # LangGraph编排
│   │   │   ├── __init__.py
│   │   │   ├── graph.py              # 状态图定义
│   │   │   ├── state.py              # 状态模型
│   │   │   └── nodes.py              # 节点实现
│   │   │
│   │   ├── tools/                    # 工具层
│   │   │   ├── __init__.py
│   │   │   ├── parser/               # DSL解析器
│   │   │   │   ├── dsl_lexer.py
│   │   │   │   ├── dsl_parser.py
│   │   │   │   └── DSL.g4            # ANTLR语法文件
│   │   │   ├── knowledge/            # 知识库
│   │   │   │   ├── pattern_registry.py
│   │   │   │   ├── cdisc_dictionary.py
│   │   │   │   └── rag.py            # RAG检索
│   │   │   ├── validator/            # 验证引擎
│   │   │   │   ├── syntax_validator.py
│   │   │   │   ├── semantic_validator.py
│   │   │   │   └── rules.py
│   │   │   └── renderer/             # 渲染引擎
│   │   │       └── table_renderer.py
│   │   │
│   │   ├── models/                   # 数据模型
│   │   │   ├── __init__.py
│   │   │   ├── sap.py                # SAP文档模型
│   │   │   ├── table_spec.py         # 表格规格
│   │   │   ├── dsl.py                # DSL模型
│   │   │   └── validation.py         # 验证结果
│   │   │
│   │   ├── api/                      # API路由
│   │   │   ├── __init__.py
│   │   │   ├── generation.py         # 生成接口
│   │   │   ├── validation.py         # 验证接口
│   │   │   └── review.py             # 审核接口
│   │   │
│   │   ├── db/                       # 数据库
│   │   │   ├── __init__.py
│   │   │   ├── postgres.py           # PostgreSQL
│   │   │   ├── weaviate_client.py    # Weaviate
│   │   │   └── redis_client.py       # Redis
│   │   │
│   │   └── utils/                    # 工具函数
│   │       ├── __init__.py
│   │       ├── llm.py                # LLM调用封装
│   │       ├── logging.py            # 日志
│   │       └── metrics.py            # 监控指标
│   │
│   ├── tests/                        # 测试
│   │   ├── unit/
│   │   ├── integration/
│   │   └── e2e/
│   │
│   ├── scripts/                      # 脚本
│   │   ├── init_db.py                # 初始化数据库
│   │   ├── load_knowledge.py         # 加载知识库
│   │   └── generate_parser.sh        # 生成ANTLR解析器
│   │
│   ├── requirements.txt
│   ├── pyproject.toml
│   └── Dockerfile
│
├── frontend/                         # 前端应用
│   ├── src/
│   │   ├── components/
│   │   │   ├── SAPUploader/          # SAP上传组件
│   │   │   ├── DSLEditor/            # DSL编辑器
│   │   │   ├── TablePreview/         # 表格预览
│   │   │   ├── ReviewPanel/          # 审核面板
│   │   │   └── AgentMonitor/         # Agent监控
│   │   │
│   │   ├── pages/
│   │   │   ├── Home.tsx
│   │   │   ├── Generation.tsx        # 生成页面
│   │   │   ├── Review.tsx            # 审核页面
│   │   │   └── History.tsx           # 历史记录
│   │   │
│   │   ├── hooks/
│   │   │   ├── useGeneration.ts
│   │   │   ├── useValidation.ts
│   │   │   └── useWebSocket.ts
│   │   │
│   │   ├── services/
│   │   │   ├── api.ts                # API客户端
│   │   │   └── websocket.ts          # WebSocket
│   │   │
│   │   ├── stores/
│   │   │   └── generationStore.ts    # 状态管理
│   │   │
│   │   ├── types/
│   │   │   └── index.ts              # TypeScript类型
│   │   │
│   │   ├── App.tsx
│   │   └── main.tsx
│   │
│   ├── public/
│   ├── package.json
│   ├── tsconfig.json
│   └── vite.config.ts
│
├── knowledge/                        # 知识库数据
│   ├── patterns/                     # Pattern定义
│   │   ├── baseline_characteristics.yaml
│   │   ├── disposition_summary.yaml
│   │   └── ...
│   │
│   ├── cdisc/                        # CDISC标准
│   │   ├── adam_variables.json
│   │   └── datasets.json
│   │
│   ├── examples/                     # Few-shot示例
│   │   ├── baseline_examples.json
│   │   └── ...
│   │
│   └── rules/                        # 验证规则
│       ├── syntax_rules.yaml
│       └── semantic_rules.yaml
│
├── grammar/                          # ANTLR语法
│   ├── DSL.g4
│   └── README.md
│
├── docker/                           # Docker配置
│   ├── docker-compose.yml
│   ├── backend.Dockerfile
│   └── frontend.Dockerfile
│
├── docs/                             # 文档
│   ├── architecture.md
│   ├── api.md
│   ├── agent_design.md
│   └── deployment.md
│
└── README.md
```

---

## 三、核心模块详细设计

### 3.1 LangGraph状态图设计

#### 状态定义

```python
# backend/app/orchestration/state.py

from typing import TypedDict, List, Optional, Literal
from pydantic import BaseModel

class TableSpec(BaseModel):
    """表格规格"""
    table_id: str
    title: str
    description: str
    variables: List[str]
    grouping_variable: Optional[str]
    population: Optional[str]
    dataset_hint: Optional[str]
    statistics_mentioned: List[str]
    footnotes: List[str]
    confidence: float

class SemanticMapping(BaseModel):
    """语义映射"""
    grammar_kind: Literal["summary", "contrast", "model", "listing"]
    pattern: str
    pattern_confidence: float
    variable_mapping: dict
    dataset: str
    population_flag: str
    statistical_method: Optional[str]
    reasoning: str

class ValidationResult(BaseModel):
    """验证结果"""
    valid: bool
    errors: List[dict]
    warnings: List[dict]
    score: float
    suggestions: List[str]

class DSLGenerationState(TypedDict):
    """LangGraph状态"""
    # 输入
    sap_text: str
    sap_document_id: str
    user_id: str
    
    # 中间状态
    table_specs: List[TableSpec]
    current_table_index: int
    semantic_mapping: Optional[SemanticMapping]
    dsl_code: str
    validation_result: Optional[ValidationResult]
    optimized_dsl: str
    
    # 控制流
    iteration_count: int
    max_iterations: int
    requires_human_review: bool
    human_feedback: Optional[dict]
    
    # 输出
    final_dsl: str
    generation_metadata: dict
    
    # 错误处理
    errors: List[str]
    current_step: str
```

#### 状态图实现

```python
# backend/app/orchestration/graph.py

from langgraph.graph import StateGraph, END
from langgraph.checkpoint.sqlite import SqliteSaver
from .state import DSLGenerationState
from .nodes import (
    document_understanding_node,
    semantic_mapping_node,
    dsl_generation_node,
    validation_node,
    optimization_node,
    human_review_node,
    error_handler_node
)

def create_dsl_generation_graph():
    """创建DSL生成状态图"""
    
    # 创建图
    workflow = StateGraph(DSLGenerationState)
    
    # 添加节点
    workflow.add_node("understand_document", document_understanding_node)
    workflow.add_node("map_semantics", semantic_mapping_node)
    workflow.add_node("generate_dsl", dsl_generation_node)
    workflow.add_node("validate_dsl", validation_node)
    workflow.add_node("optimize_dsl", optimization_node)
    workflow.add_node("human_review", human_review_node)
    workflow.add_node("handle_error", error_handler_node)
    
    # 设置入口
    workflow.set_entry_point("understand_document")
    
    # 定义边
    workflow.add_edge("understand_document", "map_semantics")
    workflow.add_edge("map_semantics", "generate_dsl")
    workflow.add_edge("generate_dsl", "validate_dsl")
    
    # 条件边：验证结果决定下一步
    def route_after_validation(state: DSLGenerationState) -> str:
        if state["validation_result"]["valid"]:
            return "optimize"
        elif state["iteration_count"] < state["max_iterations"]:
            return "regenerate"
        else:
            return "error"
    
    workflow.add_conditional_edges(
        "validate_dsl",
        route_after_validation,
        {
            "optimize": "optimize_dsl",
            "regenerate": "generate_dsl",
            "error": "handle_error"
        }
    )
    
    # 优化后的条件边
    def route_after_optimization(state: DSLGenerationState) -> str:
        if state["requires_human_review"]:
            return "review"
        else:
            return "end"
    
    workflow.add_conditional_edges(
        "optimize_dsl",
        route_after_optimization,
        {
            "review": "human_review",
            "end": END
        }
    )
    
    # 人工审核后
    workflow.add_edge("human_review", END)
    workflow.add_edge("handle_error", END)
    
    # 添加持久化（支持暂停/恢复）
    memory = SqliteSaver.from_conn_string(":memory:")
    
    return workflow.compile(checkpointer=memory)
```

#### 节点实现示例

```python
# backend/app/orchestration/nodes.py

from typing import Dict, Any
from ..agents.document_understanding import DocumentUnderstandingAgent
from ..agents.semantic_mapping import SemanticMappingAgent
from ..agents.dsl_generation import DSLGenerationAgent
from ..agents.validation import ValidationAgent
from ..agents.optimization import OptimizationAgent

async def document_understanding_node(state: DSLGenerationState) -> Dict[str, Any]:
    """文档理解节点"""
    agent = DocumentUnderstandingAgent()
    
    try:
        table_specs = await agent.extract_table_specs(state["sap_text"])
        
        return {
            "table_specs": table_specs,
            "current_table_index": 0,
            "current_step": "document_understanding",
            "errors": []
        }
    except Exception as e:
        return {
            "errors": [str(e)],
            "current_step": "document_understanding_failed"
        }

async def semantic_mapping_node(state: DSLGenerationState) -> Dict[str, Any]:
    """语义映射节点"""
    agent = SemanticMappingAgent()
    
    current_spec = state["table_specs"][state["current_table_index"]]
    
    try:
        mapping = await agent.map_to_dsl_concepts(current_spec)
        
        return {
            "semantic_mapping": mapping,
            "current_step": "semantic_mapping",
            "requires_human_review": mapping.pattern_confidence < 0.8
        }
    except Exception as e:
        return {
            "errors": state["errors"] + [str(e)],
            "current_step": "semantic_mapping_failed"
        }

async def dsl_generation_node(state: DSLGenerationState) -> Dict[str, Any]:
    """DSL生成节点"""
    agent = DSLGenerationAgent()
    
    try:
        dsl_code = await agent.generate(
            table_spec=state["table_specs"][state["current_table_index"]],
            semantic_mapping=state["semantic_mapping"]
        )
        
        return {
            "dsl_code": dsl_code,
            "iteration_count": state.get("iteration_count", 0) + 1,
            "current_step": "dsl_generation"
        }
    except Exception as e:
        return {
            "errors": state["errors"] + [str(e)],
            "current_step": "dsl_generation_failed"
        }

async def validation_node(state: DSLGenerationState) -> Dict[str, Any]:
    """验证节点"""
    agent = ValidationAgent()
    
    try:
        validation_result = await agent.validate(state["dsl_code"])
        
        return {
            "validation_result": validation_result,
            "current_step": "validation"
        }
    except Exception as e:
        return {
            "errors": state["errors"] + [str(e)],
            "current_step": "validation_failed"
        }

async def optimization_node(state: DSLGenerationState) -> Dict[str, Any]:
    """优化节点"""
    agent = OptimizationAgent()
    
    try:
        optimized_dsl = await agent.optimize(state["dsl_code"])
        
        return {
            "optimized_dsl": optimized_dsl,
            "final_dsl": optimized_dsl,
            "current_step": "optimization"
        }
    except Exception as e:
        # 优化失败不致命，使用原始DSL
        return {
            "optimized_dsl": state["dsl_code"],
            "final_dsl": state["dsl_code"],
            "current_step": "optimization_skipped"
        }

async def human_review_node(state: DSLGenerationState) -> Dict[str, Any]:
    """人工审核节点（暂停点）"""
    # 这里会暂停，等待人工输入
    # 通过interrupt机制实现
    return {
        "current_step": "awaiting_human_review"
    }

async def error_handler_node(state: DSLGenerationState) -> Dict[str, Any]:
    """错误处理节点"""
    return {
        "current_step": "error",
        "final_dsl": "",
        "generation_metadata": {
            "success": False,
            "errors": state["errors"]
        }
    }
```

---

### 3.2 Agent详细设计

#### Agent 1: 文档理解Agent

```python
# backend/app/agents/document_understanding.py

from typing import List
import re
from langchain_community.chat_models import ChatTongyi
from langchain.prompts import ChatPromptTemplate
from ..models.sap import TableSpec
from ..tools.knowledge.rag import KnowledgeRetriever

class DocumentUnderstandingAgent:
    """文档理解Agent - 从SAP中提取表格规格"""
    
    def __init__(self):
        self.llm = ChatTongyi(
            model="qwen-max",
            temperature=0.1,  # 低温度保证稳定性
            dashscope_api_key="your-api-key"
        )
        self.knowledge_retriever = KnowledgeRetriever()
        
    async def extract_table_specs(self, sap_text: str) -> List[TableSpec]:
        """从SAP文本中提取所有表格规格"""
        
        # Step 1: 分割表格
        table_sections = self._split_tables(sap_text)
        
        # Step 2: 逐个解析
        specs = []
        for section in table_sections:
            spec = await self._parse_single_table(section)
            if spec:
                specs.append(spec)
        
        return specs
    
    def _split_tables(self, sap_text: str) -> List[str]:
        """分割SAP文档中的表格描述"""
        # 使用正则表达式识别表格边界
        # 典型模式: "Table 14.1.1" 或 "表14.1.1"
        pattern = r'(?:Table|表)\s*\d+\.\d+\.\d+.*?(?=(?:Table|表)\s*\d+\.\d+\.\d+|$)'
        matches = re.finditer(pattern, sap_text, re.DOTALL | re.IGNORECASE)
        
        return [match.group(0) for match in matches]
    
    async def _parse_single_table(self, table_text: str) -> TableSpec:
        """解析单个表格描述"""
        
        # 检索相关知识
        examples = self.knowledge_retriever.retrieve_examples(
            query=table_text,
            collection="table_parsing_examples",
            top_k=3
        )
        
        # 构建prompt
        prompt = ChatPromptTemplate.from_messages([
            ("system", """你是临床试验SAP文档解析专家。
            
你的任务是从表格描述中提取结构化信息。

输出JSON格式：
{{
  "table_id": "表格编号",
  "title": "表格标题",
  "description": "表格描述",
  "variables": ["变量列表"],
  "grouping_variable": "分组变量",
  "population": "分析集",
  "dataset_hint": "数据集",
  "statistics_mentioned": ["统计量"],
  "footnotes": ["脚注"],
  "confidence": 0.0-1.0
}}

参考示例：
{examples}
"""),
            ("human", "请解析以下表格描述：\n\n{table_text}")
        ])
        
        # 调用LLM
        chain = prompt | self.llm
        response = await chain.ainvoke({
            "table_text": table_text,
            "examples": self._format_examples(examples)
        })
        
        # 解析响应
        import json
        spec_dict = json.loads(response.content)
        
        return TableSpec(**spec_dict)
    
    def _format_examples(self, examples: List[dict]) -> str:
        """格式化示例"""
        formatted = []
        for ex in examples:
            formatted.append(f"输入: {ex['input']}\n输出: {ex['output']}")
        return "\n\n".join(formatted)
```

#### Agent 2: 语义映射Agent

```python
# backend/app/agents/semantic_mapping.py

from typing import Dict, List
from langchain_community.chat_models import ChatTongyi
from langchain.prompts import ChatPromptTemplate
from ..models.table_spec import TableSpec, SemanticMapping
from ..tools.knowledge.pattern_registry import PatternRegistry
from ..tools.knowledge.cdisc_dictionary import CDISCDictionary

class SemanticMappingAgent:
    """语义映射Agent - 将表格规格映射到DSL概念"""
    
    def __init__(self):
        self.llm = ChatTongyi(model="qwen-max", temperature=0.2)
        self.pattern_registry = PatternRegistry()
        self.cdisc_dict = CDISCDictionary()
        
    async def map_to_dsl_concepts(self, table_spec: TableSpec) -> SemanticMapping:
        """将表格规格映射到DSL语义"""
        
        # Step 1: 识别grammar kind
        grammar_kind = await self._identify_grammar_kind(table_spec)
        
        # Step 2: 匹配pattern
        pattern_match = await self._match_pattern(table_spec, grammar_kind)
        
        # Step 3: 标准化变量名
        variable_mapping = self._standardize_variables(table_spec.variables)
        
        # Step 4: 识别数据集
        dataset = self._identify_dataset(table_spec, variable_mapping)
        
        # Step 5: 确定统计方法
        statistical_method = self._determine_statistical_method(
            table_spec, 
            grammar_kind, 
            pattern_match["pattern"]
        )
        
        return SemanticMapping(
            grammar_kind=grammar_kind,
            pattern=pattern_match["pattern"],
            pattern_confidence=pattern_match["confidence"],
            variable_mapping=variable_mapping,
            dataset=dataset,
            population_flag=table_spec.population or "SAFFL",
            statistical_method=statistical_method,
            reasoning=pattern_match["reasoning"]
        )
    
    async def _identify_grammar_kind(self, spec: TableSpec) -> str:
        """识别语法类型"""
        
        # 规则引擎 + LLM混合
        keywords = {
            "summary": ["汇总", "描述", "baseline", "demographics", "summary"],
            "contrast": ["比较", "差异", "对比", "contrast", "difference", "vs"],
            "model": ["模型", "调整", "ANCOVA", "MMRM", "回归", "model"],
            "listing": ["列表", "明细", "listing", "清单"]
        }
        
        # 先用规则
        for kind, kws in keywords.items():
            if any(kw in spec.description.lower() or kw in spec.title.lower() 
                   for kw in kws):
                return kind
        
        # 规则不确定时用LLM
        prompt = ChatPromptTemplate.from_messages([
            ("system", """判断表格类型：
- summary: 描述性统计汇总
- contrast: 组间对比分析
- model: 统计模型分析
- listing: 明细数据列表

只返回类型名称。"""),
            ("human", "表格标题: {title}\n描述: {description}")
        ])
        
        chain = prompt | self.llm
        response = await chain.ainvoke({
            "title

好的，我继续展开方案：

---

## 继续：Agent 2 语义映射Agent

```python
    async def _match_pattern(self, spec: TableSpec, grammar_kind: str) -> Dict:
        """匹配最合适的semantic pattern"""
        
        # 获取该grammar kind下的所有patterns
        available_patterns = self.pattern_registry.get_patterns_by_kind(grammar_kind)
        
        # 构建候选列表
        candidates = []
        for pattern in available_patterns:
            # 计算相似度
            similarity = self._calculate_similarity(spec, pattern)
            candidates.append({
                "pattern": pattern.key,
                "confidence": similarity,
                "reasoning": self._explain_match(spec, pattern)
            })
        
        # 排序
        candidates.sort(key=lambda x: x["confidence"], reverse=True)
        
        # 如果最高置信度低于阈值，使用LLM辅助
        if candidates[0]["confidence"] < 0.7:
            llm_result = await self._llm_pattern_match(spec, available_patterns)
            return llm_result
        
        return candidates[0]
    
    def _calculate_similarity(self, spec: TableSpec, pattern: dict) -> float:
        """计算表格规格与pattern的相似度"""
        score = 0.0
        
        # 关键词匹配
        pattern_keywords = pattern.get("keywords", [])
        text = f"{spec.title} {spec.description}".lower()
        keyword_matches = sum(1 for kw in pattern_keywords if kw.lower() in text)
        score += (keyword_matches / len(pattern_keywords)) * 0.4
        
        # 变量类型匹配
        required_vars = pattern.get("required_slots", {}).get("variables", [])
        if required_vars:
            var_match = len(set(spec.variables) & set(required_vars)) / len(required_vars)
            score += var_match * 0.3
        
        # 统计方法匹配
        if pattern.get("default_stat_policy"):
            stat_keywords = pattern["default_stat_policy"].get("keywords", [])
            stat_matches = sum(1 for s in spec.statistics_mentioned 
                             if any(kw in s.lower() for kw in stat_keywords))
            score += (stat_matches / max(len(spec.statistics_mentioned), 1)) * 0.3
        
        return min(score, 1.0)
    
    def _standardize_variables(self, variables: List[str]) -> Dict[str, dict]:
        """标准化变量名到CDISC标准"""
        mapping = {}
        
        for var in variables:
            # 查询CDISC字典
            standard = self.cdisc_dict.lookup(var)
            if standard:
                mapping[var] = {
                    "standard_name": standard["name"],
                    "type": standard["type"],
                    "dataset": standard["dataset"],
                    "label": standard["label"]
                }
            else:
                # 未找到，保持原样但标记
                mapping[var] = {
                    "standard_name": var,
                    "type": "unknown",
                    "dataset": "unknown",
                    "needs_review": True
                }
        
        return mapping
    
    def _identify_dataset(self, spec: TableSpec, var_mapping: dict) -> str:
        """识别应使用的数据集"""
        
        # 优先使用hint
        if spec.dataset_hint:
            return spec.dataset_hint
        
        # 根据变量推断
        datasets = [v["dataset"] for v in var_mapping.values() 
                   if v["dataset"] != "unknown"]
        
        if datasets:
            # 返回最常见的数据集
            from collections import Counter
            return Counter(datasets).most_common(1)[0][0]
        
        # 默认
        return "ADSL"
```

---

#### Agent 3: DSL生成Agent

```python
# backend/app/agents/dsl_generation.py

from typing import Optional
from langchain_community.chat_models import ChatTongyi
from langchain.prompts import ChatPromptTemplate
from ..models.table_spec import TableSpec, SemanticMapping
from ..tools.knowledge.pattern_registry import PatternRegistry

class DSLGenerationAgent:
    """DSL生成Agent - 生成DSL代码"""
    
    def __init__(self):
        self.llm = ChatTongyi(model="qwen-max", temperature=0.1)
        self.pattern_registry = PatternRegistry()
        
    async def generate(
        self, 
        table_spec: TableSpec, 
        semantic_mapping: SemanticMapping
    ) -> str:
        """生成DSL代码"""
        
        # 获取pattern定义
        pattern_def = self.pattern_registry.get_pattern(semantic_mapping.pattern)
        
        # 策略选择：模板 vs LLM
        if self._should_use_template(pattern_def, semantic_mapping):
            return self._generate_from_template(table_spec, semantic_mapping, pattern_def)
        else:
            return await self._generate_with_llm(table_spec, semantic_mapping, pattern_def)
    
    def _should_use_template(self, pattern_def: dict, mapping: SemanticMapping) -> bool:
        """判断是否使用模板生成"""
        # 高置信度 + 标准pattern → 使用模板
        return (
            mapping.pattern_confidence > 0.85 and
            pattern_def.get("has_template", False) and
            pattern_def.get("maturity") == "stable"
        )
    
    def _generate_from_template(
        self, 
        spec: TableSpec, 
        mapping: SemanticMapping, 
        pattern_def: dict
    ) -> str:
        """基于模板生成DSL"""
        
        template = pattern_def["template"]
        
        # 填充槽位
        variables = " + ".join([v["standard_name"] 
                               for v in mapping.variable_mapping.values()])
        
        dsl_code = template.format(
            variables=variables,
            grouping=spec.grouping_variable or "TRT01A",
            dataset=mapping.dataset,
            population=mapping.population_flag,
            title=spec.title,
            pattern=mapping.pattern
        )
        
        # 添加可选配置
        if mapping.statistical_method:
            dsl_code = self._add_method_config(dsl_code, mapping.statistical_method)
        
        return dsl_code
    
    async def _generate_with_llm(
        self, 
        spec: TableSpec, 
        mapping: SemanticMapping, 
        pattern_def: dict
    ) -> str:
        """使用LLM生成DSL"""
        
        # 获取few-shot examples
        examples = pattern_def.get("dsl_examples", [])[:3]
        
        # 构建prompt
        prompt = ChatPromptTemplate.from_messages([
            ("system", """你是临床试验DSL代码生成专家。

DSL语法规则：
1. 四种主要类型：summary, contrast, model, listing
2. 每个block必须包含：pattern, use, population, title
3. 使用end结束block
4. 变量用+连接，如：AGE + SEX + RACE

Pattern: {pattern}
Pattern说明: {pattern_description}

必需字段：
{required_fields}

可选字段：
{optional_fields}

参考示例：
{examples}

请严格按照语法规则生成DSL代码。只输出代码，不要解释。
"""),
            ("human", """生成DSL代码：

表格标题: {title}
表格描述: {description}
变量: {variables}
分组变量: {grouping}
数据集: {dataset}
分析集: {population}
统计方法: {method}
""")
        ])
        
        # 调用LLM
        chain = prompt | self.llm
        response = await chain.ainvoke({
            "pattern": mapping.pattern,
            "pattern_description": pattern_def.get("description", ""),
            "required_fields": self._format_fields(pattern_def.get("required_slots", {})),
            "optional_fields": self._format_fields(pattern_def.get("optional_slots", {})),
            "examples": self._format_examples(examples),
            "title": spec.title,
            "description": spec.description,
            "variables": ", ".join([v["standard_name"] 
                                   for v in mapping.variable_mapping.values()]),
            "grouping": spec.grouping_variable or "TRT01A",
            "dataset": mapping.dataset,
            "population": mapping.population_flag,
            "method": mapping.statistical_method or "默认"
        })
        
        # 提取代码块
        dsl_code = self._extract_code_block(response.content)
        
        return dsl_code
    
    def _extract_code_block(self, text: str) -> str:
        """从LLM响应中提取代码块"""
        import re
        
        # 尝试提取```tdsl ... ```
        match = re.search(r'```(?:tdsl)?\n(.*?)\n```', text, re.DOTALL)
        if match:
            return match.group(1).strip()
        
        # 否则返回全部
        return text.strip()
```

---

#### Agent 4: 验证Agent

```python
# backend/app/agents/validation.py

from typing import List, Dict
from ..models.validation import ValidationResult, ValidationError
from ..tools.parser.dsl_parser import DSLParser
from ..tools.validator.semantic_validator import SemanticValidator
from ..tools.knowledge.pattern_registry import PatternRegistry

class ValidationAgent:
    """验证Agent - 多层次验证DSL代码"""
    
    def __init__(self):
        self.parser = DSLParser()
        self.semantic_validator = SemanticValidator()
        self.pattern_registry = PatternRegistry()
        
    async def validate(self, dsl_code: str) -> ValidationResult:
        """执行完整验证"""
        
        errors = []
        warnings = []
        
        # Layer 1: 语法验证
        syntax_result = self._validate_syntax(dsl_code)
        errors.extend(syntax_result["errors"])
        
        if errors:
            # 语法错误直接返回
            return ValidationResult(
                valid=False,
                errors=errors,
                warnings=[],
                score=0.0,
                suggestions=self._generate_syntax_suggestions(errors)
            )
        
        # Layer 2: 语义验证
        semantic_result = self._validate_semantics(dsl_code)
        errors.extend(semantic_result["errors"])
        warnings.extend(semantic_result["warnings"])
        
        # Layer 3: Pattern验证
        pattern_result = self._validate_pattern(dsl_code)
        errors.extend(pattern_result["errors"])
        warnings.extend(pattern_result["warnings"])
        
        # Layer 4: 最佳实践检查
        best_practice_result = self._check_best_practices(dsl_code)
        warnings.extend(best_practice_result["warnings"])
        
        # 计算分数
        score = self._calculate_score(errors, warnings)
        
        return ValidationResult(
            valid=len(errors) == 0,
            errors=errors,
            warnings=warnings,
            score=score,
            suggestions=self._generate_suggestions(errors, warnings)
        )
    
    def _validate_syntax(self, dsl_code: str) -> Dict:
        """语法验证 - 使用ANTLR Parser"""
        try:
            ast = self.parser.parse(dsl_code)
            return {"errors": [], "ast": ast}
        except Exception as e:
            return {
                "errors": [{
                    "level": "error",
                    "type": "syntax",
                    "line": getattr(e, "line", 0),
                    "column": getattr(e, "column", 0),
                    "message": str(e)
                }]
            }
    
    def _validate_semantics(self, dsl_code: str) -> Dict:
        """语义验证"""
        errors = []
        warnings = []
        
        # 解析DSL
        ast = self.parser.parse(dsl_code)
        
        # 检查必需字段
        required_fields = ["pattern", "use", "title"]
        for field in required_fields:
            if not self._has_field(ast, field):
                errors.append({
                    "level": "error",
                    "type": "missing_field",
                    "field": field,
                    "message": f"缺少必需字段: {field}"
                })
        
        # 检查变量定义
        variables = self._extract_variables(ast)
        for var in variables:
            if not self._is_valid_variable_name(var):
                warnings.append({
                    "level": "warning",
                    "type": "variable_naming",
                    "variable": var,
                    "message": f"变量名 '{var}' 不符合CDISC命名规范"
                })
        
        # 检查数据集
        dataset = self._extract_dataset(ast)
        if dataset and not self._is_valid_dataset(dataset):
            errors.append({
                "level": "error",
                "type": "invalid_dataset",
                "dataset": dataset,
                "message": f"未知的数据集: {dataset}"
            })
        
        return {"errors": errors, "warnings": warnings}
    
    def _validate_pattern(self, dsl_code: str) -> Dict:
        """Pattern验证"""
        errors = []
        warnings = []
        
        ast = self.parser.parse(dsl_code)
        
        # 提取pattern
        pattern_name = self._extract_pattern(ast)
        if not pattern_name:
            return {"errors": [], "warnings": []}
        
        # 获取pattern定义
        pattern_def = self.pattern_registry.get_pattern(pattern_name)
        if not pattern_def:
            errors.append({
                "level": "error",
                "type": "unknown_pattern",
                "pattern": pattern_name,
                "message": f"未知的pattern: {pattern_name}"
            })
            return {"errors": errors, "warnings": []}
        
        # 检查grammar kind匹配
        grammar_kind = self._extract_grammar_kind(ast)
        if grammar_kind != pattern_def["grammar_kind"]:
            errors.append({
                "level": "error",
                "type": "pattern_mismatch",
                "message": f"Pattern '{pattern_name}' 应用于 {pattern_def['grammar_kind']}，但使用了 {grammar_kind}"
            })
        
        # 检查必需槽位
        required_slots = pattern_def.get("required_slots", {})
        for slot, requirements in required_slots.items():
            if not self._check_slot(ast, slot, requirements):
                errors.append({
                    "level": "error",
                    "type": "missing_slot",
                    "slot": slot,
                    "message": f"Pattern '{pattern_name}' 缺少必需槽位: {slot}"
                })
        
        return {"errors": errors, "warnings": warnings}
    
    def _check_best_practices(self, dsl_code: str) -> Dict:
        """最佳实践检查"""
        warnings = []
        
        ast = self.parser.parse(dsl_code)
        
        # 检查是否显式指定stats
        if self._is_summary(ast) and not self._has_field(ast, "stats"):
            warnings.append({
                "level": "warning",
                "type": "best_practice",
                "message": "建议显式指定stats配置"
            })
        
        # 检查是否指定layout
        if not self._has_field(ast, "layout"):
            warnings.append({
                "level": "warning",
                "type": "best_practice",
                "message": "建议显式指定layout"
            })
        
        # 检查title是否有意义
        title = self._extract_title(ast)
        if title and len(title) < 10:
            warnings.append({
                "level": "warning",
                "type": "best_practice",
                "message": "表格标题过短，建议使用更描述性的标题"
            })
        
        return {"warnings": warnings}
    
    def _calculate_score(self, errors: List, warnings: List) -> float:
        """计算质量分数"""
        if errors:
            return 0.0
        
        # 基础分100
        score = 100.0
        
        # 每个warning扣5分
        score -= len(warnings) * 5
        
        return max(score / 100.0, 0.0)
```

---

#### Agent 5: 优化Agent

```python
# backend/app/agents/optimization.py

from typing import List, Tuple
from langchain_community.chat_models import ChatTongyi
from ..tools.parser.dsl_parser import DSLParser

class OptimizationAgent:
    """优化Agent - 优化DSL代码"""
    
    def __init__(self):
        self.llm = ChatTongyi(model="qwen-max", temperature=0.1)
        self.parser = DSLParser()
        
    async def optimize(self, dsl_code: str) -> str:
        """优化DSL代码"""
        
        optimizations = []
        
        # 1. 代码格式化
        formatted = self._format_code(dsl_code)
        if formatted != dsl_code:
            optimizations.append(("format", formatted))
            dsl_code = formatted
        
        # 2. 添加有用的默认值
        with_defaults = self._add_smart_defaults(dsl_code)
        if with_defaults != dsl_code:
            optimizations.append(("defaults", with_defaults))
            dsl_code = with_defaults
        
        # 3. 优化变量顺序
        reordered = self._reorder_variables(dsl_code)
        if reordered != dsl_code:
            optimizations.append(("reorder", reordered))
            dsl_code = reordered
        
        # 4. 统一命名风格
        standardized = self._standardize_naming(dsl_code)
        if standardized != dsl_code:
            optimizations.append(("naming", standardized))
            dsl_code = standardized
        
        return dsl_code
    
    def _format_code(self, dsl_code: str) -> str:
        """格式化代码"""
        lines = dsl_code.split('\n')
        formatted_lines = []
        indent_level = 0
        
        for line in lines:
            stripped = line.strip()
            
            if not stripped:
                continue
            
            # end减少缩进
            if stripped == "end":
                indent_level = max(0, indent_level - 1)
            
            # 添加缩进
            formatted_lines.append("  " * indent_level + stripped)
            
            # block head增加缩进
            if any(stripped.startswith(kw) for kw in ["summary", "contrast", "model", "listing"]):
                indent_level += 1
        
        return "\n".join(formatted_lines)
    
    def _add_smart_defaults(self, dsl_code: str) -> str:
        """添加智能默认值"""
        ast = self.parser.parse(dsl_code)
        
        additions = []
        
        # 如果是summary且没有show，添加默认show
        if self._is_summary(ast) and not self._has_field(ast, "show"):
            additions.append("  show total,missing")
        
        # 如果是contrast且没有report，添加默认report
        if self._is_contrast(ast) and not self._has_field(ast, "report"):
            additions.append("  report estimate,ci95,p_value")
        
        if additions:
            # 在end前插入
            lines = dsl_code.split('\n')
            end_index = next(i for i, line in enumerate(lines) if line.strip() == "end")
            lines[end_index:end_index] = additions
            return '\n'.join(lines)
        
        return dsl_code
    
    def _reorder_variables(self, dsl_code: str) -> str:
        """优化变量顺序 - 按临床惯例排序"""
        # 例如：人口学变量通常按 AGE, SEX, RACE, REGION 顺序
        # 这里简化处理
        return dsl_code
    
    def _standardize_naming(self, dsl_code: str) -> str:
        """统一命名风格"""
        # 例如：统一使用大写变量名
        return dsl_code
```

---

### 3.3 工具层详细设计

#### ANTLR4 DSL语法定义

```antlr
// grammar/DSL.g4

grammar DSL;

// 词法规则
program: block+ EOF;

block: blockHead statement* END;

blockHead
    : SUMMARY variables (BY variable)? 
    | CONTRAST variables (BY variable (COMMA variable)*)? 
    | MODEL formula
    | LISTING variables
    ;

statement
    : PATTERN ID
    | USE ID
    | POPULATION ID
    | TITLE STRING
    | STATS statsConfig
    | LAYOUT ID
    | WHERE condition
    | VISIT visitSpec
    | METHOD methodSpec
    | COMPARE compareSpec
    | REPORT reportItems
    | SHOW showItems
    | FOOTNOTE STRING
    | ALPHA NUMBER
    | SIDEDNESS (ONE_SIDED | TWO_SIDED)
    | SUPERIORITY directionSpec
    | NON_INFERIORITY directionSpec NUMBER
    | EQUIVALENCE NUMBER
    ;

variables: variable (PLUS variable)*;
variable: ID;

formula: variable TILDE terms;
terms: term (PLUS term)*;
term: variable (STAR variable)?;

condition: variable (EQ | NE) (STRING | ID);

statsConfig: ID EQ statsList (COMMA ID EQ statsList)*;
statsList: ID (COMMA ID)*;

compareSpec
    : AUTO
    | BY variable
    | ALL_VS_CONTROL REFERENCE STRING
    | REFERENCE STRING VS STRING
    ;

directionSpec: HIGHER_BETTER | LOWER_BETTER;

reportItems: ID (COMMA ID)*;
showItems: ID (COMMA ID)*;

visitSpec: ID (EQ STRING)?;
methodSpec: ID (DOT ID)?;

// 关键字
SUMMARY: 'summary';
CONTRAST: 'contrast';
MODEL: 'model';
LISTING: 'listing';
END: 'end';
PATTERN: 'pattern';
USE: 'use';
POPULATION: 'population';
TITLE: 'title';
STATS: 'stats';
LAYOUT: 'layout';
WHERE: 'where';
VISIT: 'visit';
METHOD: 'method';
COMPARE: 'compare';
REPORT: 'report';
SHOW: 'show';
FOOTNOTE: 'footnote';
ALPHA: 'alpha';
SIDEDNESS: 'sidedness';
SUPERIORITY: 'superiority';
NON_INFERIORITY: 'non_inferiority' | 'noninferiority';
EQUIVALENCE: 'equivalence';

BY: 'by';
AUTO: 'auto';
ALL_VS_CONTROL: 'all_vs_control';
REFERENCE: 'reference';
VS: 'vs';
HIGHER_BETTER: 'higher_better';
LOWER_BETTER: 'lower_better';
ONE_SIDED: 'one_sided';
TWO_SIDED: 'two_sided';

// 操作符
PLUS: '+';
STAR: '*';
TILDE: '~';
EQ: '=' | '==';
NE: '!=';
COMMA: ',';
DOT: '.';

// 字面量
ID: [A-Z][A-Z0-9_]*;
STRING: '"' ~["]* '"';
NUMBER: [0-9]+ ('.' [0-9]+)?;

// 空白
WS: [ \t\r\n]+ -> skip;
COMMENT: '#' ~[\r\n]* -> skip;
```

#### DSL Parser实现

```python
# backend/app/tools/parser/dsl_parser.py

from antlr4 import *
from .generated.DSLLexer import DSLLexer
from .generated.DSLParser import DSLParser as AntlrDSLParser
from .generated.DSLVisitor import DSLVisitor
from typing import Dict, Any

class DSLASTBuilder(DSLVisitor):
    """构建AST"""
    
    def visitProgram(self, ctx):
        return {
            "type": "program",
            "blocks": [self.visit(block) for block in ctx.block()]
        }
    
    def visitBlock(self, ctx):
        return {
            "type": "block",
            "head": self.visit(ctx.blockHead()),
            "statements": [self.visit(stmt) for stmt in ctx.statement()]
        }
    
    def visitBlockHead(self, ctx):
        if ctx.SUMMARY():
            return {
                "kind": "summary",
                "variables": self.visit(ctx.variables()),
                "by": self.visit(ctx.variable()) if ctx.BY() else None
            }
        elif ctx.CONTRAST():
            return {
                "kind": "contrast",
                "variables": self.visit(ctx.variables()),
                "by": [self.visit(v) for v in ctx.variable()] if ctx.BY() else []
            }
        # ... 其他类型
    
    def visitStatement(self, ctx):
        if ctx.PATTERN():
            return {"type": "pattern", "value": ctx.ID().getText()}
        elif ctx.USE():
            return {"type": "use", "value": ctx.ID().getText()}
        elif ctx.TITLE():
            return {"type": "title", "value": ctx.STRING().getText().strip('"')}
        # ... 其他语句
    
    def visitVariables(self, ctx):
        return [self.visit(v) for v in ctx.variable()]
    
    def visitVariable(self, ctx):
        return ctx.ID().getText()

class DSLParser:
    """DSL解析器"""
    
    def parse(self, dsl_code: str) -> Dict[str, Any]:
        """解析DSL代码为AST"""
        try:
            # 创建输入流
            input_stream = InputStream(dsl_code)
            
            # 词法分析
            lexer = DSLLexer(input_stream)
            token_stream = CommonTokenStream(lexer)
            
            # 语法分析
            parser = AntlrDSLParser(token_stream)
            tree = parser.program()
            
            # 构建AST
            visitor = DSLASTBuilder()
            ast = visitor.visit(tree)
            
            return ast
            
        except Exception as e:
            raise SyntaxError(f"DSL解析失败: {str(e)}")
    
    def validate_syntax(self, dsl_code: str) -> bool:
        """仅验证语法"""
        try:
            self.parse(dsl_code)
            return True
        except:
            return False
```

---

### 3.4 知识库设计

#### Pattern Registry

```python
# backend/app/tools/knowledge/pattern_registry.py

import yaml
from pathlib import Path
from typing import Dict, List, Optional

class PatternRegistry:
    """Pattern注册表"""
    
    def __init__(self, patterns_dir: str = "knowledge/patterns"):
        self.patterns_dir = Path(patterns_dir)
        self.patterns = self._load_patterns()
    
    def _load_patterns(self) -> Dict[str, dict]:
        """加载所有pattern定义"""
        patterns = {}
        
        for pattern_file in self.patterns_dir.glob("*.yaml"):
            with open(pattern_file, 'r', encoding='utf-8') as f:
                pattern_data = yaml.safe_load(f)
                patterns[pattern_data["key"]] = pattern_data
        
        return patterns
    
    def get_pattern(self, key: str) -> Optional[dict]:
        """获取pattern定义"""
        return self.patterns.get(key)
    
    def get_patterns_by_kind(self, grammar_kind: str) -> List[dict]:
        """获取指定grammar kind的所有patterns"""
        return [p for p in self.patterns.values() 
                if p["grammar_kind"] == grammar_kind]
    
    def search_patterns(self, query: str, top_k: int = 5) -> List[dict]:
        """搜索相关patterns"""
        # 简单的关键词匹配
        results = []
        query_lower = query.lower()
        
        for pattern in self.patterns.values():
            score = 0
            
            # 匹配关键词
            keywords = pattern.get("keywords", [])
            for kw in keywords:
                if kw.lower() in query_lower:
                    score += 1
            
            # 匹配描述
            if query_lower in pattern.get("description", "").lower():
                score += 2
            
            if score > 0:
                results.append((score, pattern))
        
        # 排序并返回top_k
        results.sort(key=lambda x: x[0], reverse=True)
        return [p for _, p in results[:top_k]]
```

#### Pattern定义示例

```yaml
# knowledge/patterns/baseline_characteristics.yaml

key: baseline_characteristics
label: "Baseline Characteristics"
grammar_kind: summary
clinical_domain: demography

description: |
  基线人口学和疾病特征表。用于展示受试者在基线时的人口学特征
  （如年龄、性别、种族）和疾病相关特征。

keywords:
  - baseline
  - demographics
  - characteristics
  - 基线
  - 人口学
  - 特征

required_slots:
  variables:
    description: "分析变量列表"
    examples: ["AGE", "SEX", "RACE", "BMI"]
  treatment:
    description: "治疗组变量"
    examples: ["TRT01A", "TRTA"]

optional_slots:
  population:
    description: "分析集"
    default: "SAFFL"
  dataset:
    description: "数据集"
    default: "ADSL"
  stats:
    description: "统计量配置"
    default: "continuous=mean_sd,median_q1q3,min_max categorical=count_pct"

dataset_expectations:
  primary: "ADSL"
  variables:
    - name: "AGE"
      type: "continuous"
      required: false
    - name: "SEX"
      type: "categorical"
      required: false
    - name: "

好的，继续：

```yaml
# 继续 baseline_characteristics.yaml

dataset_expectations:
  primary: "ADSL"
  variables:
    - name: "AGE"
      type: "continuous"
      required: false
    - name: "SEX"
      type: "categorical"
      required: false
    - name: "RACE"
      type: "categorical"
      required: false

default_projection_pattern: "baseline_standard_layout"

compatible_projection_patterns:
  - "baseline_standard_layout"
  - "baseline_compact_layout"
  - "group_plus_total_columns"

default_stat_policy:
  continuous:
    - "mean_sd"
    - "median_q1q3"
    - "min_max"
  categorical:
    - "count_pct"

default_execution_policy:
  method: "descriptive_summary"
  
default_report_items:
  - "n"
  - "mean"
  - "sd"
  - "median"
  - "q1"
  - "q3"
  - "min"
  - "max"

validation_rules:
  - rule: "must_have_treatment_variable"
    message: "基线特征表必须指定分组变量"
  - rule: "variables_must_be_in_adsl"
    message: "变量必须存在于ADSL数据集"

has_template: true
template: |
  summary {variables} by {treatment}
    pattern baseline_characteristics
    use {dataset}
    population {population}
    stats continuous=mean_sd,median_q1q3,min_max
    stats categorical=count_pct
    show total,missing
    layout baseline_standard_layout
    title "{title}"
  end

dsl_examples:
  - input: "Table 14.1.1 Demographics and Baseline Characteristics"
    output: |
      summary AGE + SEX + RACE + BMI by TRT01A
        pattern baseline_characteristics
        use ADSL
        population SAFFL
        stats continuous=mean_sd,median_q1q3,min_max
        stats categorical=count_pct
        show total,missing
        layout baseline_standard_layout
        title "Demographics and Baseline Characteristics"
      end
  
  - input: "按治疗组汇总基线人口学特征"
    output: |
      summary AGE + SEX + RACE by TRT01A
        pattern baseline_characteristics
        use ADSL
        population SAFFL
        title "Baseline Demographics"
      end

template_affinity: high
maturity: stable
version: "1.0"
last_updated: "2024-01-15"
```

---

#### RAG知识检索

```python
# backend/app/tools/knowledge/rag.py

import weaviate
from typing import List, Dict
from sentence_transformers import SentenceTransformer

class KnowledgeRetriever:
    """知识库检索 - 使用Weaviate向量数据库"""
    
    def __init__(self, weaviate_url: str = "http://localhost:8080"):
        self.client = weaviate.Client(weaviate_url)
        self.encoder = SentenceTransformer('paraphrase-multilingual-MiniLM-L12-v2')
        
    def retrieve_examples(
        self, 
        query: str, 
        collection: str = "dsl_examples",
        top_k: int = 3
    ) -> List[Dict]:
        """检索相关示例"""
        
        # 编码查询
        query_vector = self.encoder.encode(query).tolist()
        
        # 向量搜索
        result = (
            self.client.query
            .get(collection, ["input", "output", "pattern", "metadata"])
            .with_near_vector({"vector": query_vector})
            .with_limit(top_k)
            .do()
        )
        
        examples = result["data"]["Get"][collection]
        return examples
    
    def add_example(
        self, 
        input_text: str, 
        output_dsl: str, 
        pattern: str,
        metadata: Dict = None
    ):
        """添加新示例到知识库"""
        
        # 编码
        vector = self.encoder.encode(input_text).tolist()
        
        # 存储
        self.client.data_object.create(
            data_object={
                "input": input_text,
                "output": output_dsl,
                "pattern": pattern,
                "metadata": metadata or {}
            },
            class_name="dsl_examples",
            vector=vector
        )
    
    def retrieve_similar_tables(
        self, 
        table_spec: Dict, 
        top_k: int = 5
    ) -> List[Dict]:
        """检索相似的历史表格"""
        
        # 构建查询文本
        query = f"{table_spec['title']} {table_spec['description']}"
        
        return self.retrieve_examples(
            query=query,
            collection="historical_tables",
            top_k=top_k
        )
```

---

### 3.5 API层设计

#### FastAPI主应用

```python
# backend/app/main.py

from fastapi import FastAPI, WebSocket, HTTPException
from fastapi.middleware.cors import CORSMiddleware
from contextlib import asynccontextmanager
import uvicorn

from .api import generation, validation, review
from .db.postgres import init_db
from .db.weaviate_client import init_weaviate
from .config import settings

@asynccontextmanager
async def lifespan(app: FastAPI):
    """应用生命周期管理"""
    # 启动时
    await init_db()
    await init_weaviate()
    print("✓ 数据库初始化完成")
    
    yield
    
    # 关闭时
    print("✓ 应用关闭")

app = FastAPI(
    title="Clinical DSL Generator",
    description="多Agent临床DSL生成系统",
    version="1.0.0",
    lifespan=lifespan
)

# CORS配置
app.add_middleware(
    CORSMiddleware,
    allow_origins=settings.CORS_ORIGINS,
    allow_credentials=True,
    allow_methods=["*"],
    allow_headers=["*"],
)

# 注册路由
app.include_router(generation.router, prefix="/api/generation", tags=["generation"])
app.include_router(validation.router, prefix="/api/validation", tags=["validation"])
app.include_router(review.router, prefix="/api/review", tags=["review"])

@app.get("/")
async def root():
    return {"message": "Clinical DSL Generator API", "version": "1.0.0"}

@app.get("/health")
async def health_check():
    return {"status": "healthy"}

if __name__ == "__main__":
    uvicorn.run(
        "app.main:app",
        host="0.0.0.0",
        port=8000,
        reload=True
    )
```

#### 生成API

```python
# backend/app/api/generation.py

from fastapi import APIRouter, HTTPException, BackgroundTasks, WebSocket
from pydantic import BaseModel
from typing import List, Optional
import asyncio
import json

from ..orchestration.graph import create_dsl_generation_graph
from ..orchestration.state import DSLGenerationState
from ..db.postgres import save_generation_task, update_task_status

router = APIRouter()

class GenerationRequest(BaseModel):
    sap_text: str
    user_id: str
    project_id: Optional[str] = None
    options: Optional[dict] = {}

class GenerationResponse(BaseModel):
    task_id: str
    status: str
    message: str

class GenerationResult(BaseModel):
    task_id: str
    dsl_code: str
    table_specs: List[dict]
    validation_result: dict
    metadata: dict

@router.post("/generate", response_model=GenerationResponse)
async def generate_dsl(
    request: GenerationRequest,
    background_tasks: BackgroundTasks
):
    """
    生成DSL代码（异步）
    
    流程：
    1. 创建任务记录
    2. 后台执行Agent流程
    3. 返回task_id供查询
    """
    
    # 创建任务
    task_id = await save_generation_task(
        user_id=request.user_id,
        sap_text=request.sap_text,
        project_id=request.project_id
    )
    
    # 后台执行
    background_tasks.add_task(
        execute_generation,
        task_id=task_id,
        request=request
    )
    
    return GenerationResponse(
        task_id=task_id,
        status="processing",
        message="DSL生成任务已启动"
    )

async def execute_generation(task_id: str, request: GenerationRequest):
    """执行生成流程"""
    try:
        # 创建状态图
        graph = create_dsl_generation_graph()
        
        # 初始状态
        initial_state = DSLGenerationState(
            sap_text=request.sap_text,
            sap_document_id=task_id,
            user_id=request.user_id,
            table_specs=[],
            current_table_index=0,
            semantic_mapping=None,
            dsl_code="",
            validation_result=None,
            optimized_dsl="",
            iteration_count=0,
            max_iterations=3,
            requires_human_review=False,
            human_feedback=None,
            final_dsl="",
            generation_metadata={},
            errors=[],
            current_step="start"
        )
        
        # 执行图
        config = {"configurable": {"thread_id": task_id}}
        
        async for state in graph.astream(initial_state, config):
            # 更新任务状态
            await update_task_status(
                task_id=task_id,
                status=state.get("current_step", "processing"),
                data=state
            )
            
            # 如果需要人工审核，暂停
            if state.get("requires_human_review"):
                await update_task_status(
                    task_id=task_id,
                    status="awaiting_review",
                    data=state
                )
                break
        
        # 完成
        if not state.get("requires_human_review"):
            await update_task_status(
                task_id=task_id,
                status="completed",
                data=state
            )
            
    except Exception as e:
        await update_task_status(
            task_id=task_id,
            status="failed",
            error=str(e)
        )

@router.get("/task/{task_id}", response_model=GenerationResult)
async def get_task_result(task_id: str):
    """查询任务结果"""
    from ..db.postgres import get_task_by_id
    
    task = await get_task_by_id(task_id)
    
    if not task:
        raise HTTPException(status_code=404, detail="任务不存在")
    
    return GenerationResult(
        task_id=task_id,
        dsl_code=task.get("final_dsl", ""),
        table_specs=task.get("table_specs", []),
        validation_result=task.get("validation_result", {}),
        metadata=task.get("generation_metadata", {})
    )

@router.websocket("/ws/generate")
async def websocket_generate(websocket: WebSocket):
    """
    WebSocket实时生成
    
    客户端可以实时接收Agent执行进度
    """
    await websocket.accept()
    
    try:
        # 接收请求
        data = await websocket.receive_json()
        request = GenerationRequest(**data)
        
        # 创建图
        graph = create_dsl_generation_graph()
        
        # 初始状态
        initial_state = DSLGenerationState(
            sap_text=request.sap_text,
            sap_document_id="ws_" + request.user_id,
            user_id=request.user_id,
            table_specs=[],
            current_table_index=0,
            semantic_mapping=None,
            dsl_code="",
            validation_result=None,
            optimized_dsl="",
            iteration_count=0,
            max_iterations=3,
            requires_human_review=False,
            human_feedback=None,
            final_dsl="",
            generation_metadata={},
            errors=[],
            current_step="start"
        )
        
        # 流式执行
        async for state in graph.astream(initial_state):
            # 发送进度
            await websocket.send_json({
                "type": "progress",
                "step": state.get("current_step"),
                "data": {
                    "dsl_code": state.get("dsl_code", ""),
                    "validation": state.get("validation_result"),
                    "requires_review": state.get("requires_human_review", False)
                }
            })
            
            # 如果需要人工审核
            if state.get("requires_human_review"):
                await websocket.send_json({
                    "type": "review_required",
                    "data": state
                })
                
                # 等待人工反馈
                feedback = await websocket.receive_json()
                
                # 继续执行（带反馈）
                # TODO: 实现反馈注入
        
        # 完成
        await websocket.send_json({
            "type": "completed",
            "data": {
                "dsl_code": state.get("final_dsl"),
                "metadata": state.get("generation_metadata")
            }
        })
        
    except Exception as e:
        await websocket.send_json({
            "type": "error",
            "message": str(e)
        })
    finally:
        await websocket.close()
```

---

### 3.6 前端设计

#### DSL编辑器组件

```typescript
// frontend/src/components/DSLEditor/index.tsx

import React, { useEffect, useRef } from 'react';
import * as monaco from 'monaco-editor';
import { Card } from 'antd';

// DSL语言定义
const dslLanguageDefinition = {
  keywords: [
    'summary', 'contrast', 'model', 'listing', 'end',
    'pattern', 'use', 'population', 'title', 'stats',
    'layout', 'where', 'visit', 'method', 'compare',
    'report', 'show', 'by', 'footnote'
  ],
  operators: ['+', '*', '~', '=', '==', '!='],
  symbols: /[+*~=!,]/,
  
  tokenizer: {
    root: [
      // 关键字
      [/[a-z_$][\w$]*/, {
        cases: {
          '@keywords': 'keyword',
          '@default': 'identifier'
        }
      }],
      
      // 变量名（大写）
      [/[A-Z][A-Z0-9_]*/, 'variable'],
      
      // 字符串
      [/"([^"\\]|\\.)*$/, 'string.invalid'],
      [/"/, 'string', '@string'],
      
      // 数字
      [/\d+(\.\d+)?/, 'number'],
      
      // 注释
      [/#.*$/, 'comment'],
      
      // 空白
      [/[ \t\r\n]+/, ''],
    ],
    
    string: [
      [/[^\\"]+/, 'string'],
      [/"/, 'string', '@pop']
    ],
  }
};

interface DSLEditorProps {
  value: string;
  onChange: (value: string) => void;
  readOnly?: boolean;
  height?: string;
}

export const DSLEditor: React.FC<DSLEditorProps> = ({
  value,
  onChange,
  readOnly = false,
  height = '500px'
}) => {
  const editorRef = useRef<monaco.editor.IStandaloneCodeEditor | null>(null);
  const containerRef = useRef<HTMLDivElement>(null);
  
  useEffect(() => {
    if (!containerRef.current) return;
    
    // 注册DSL语言
    monaco.languages.register({ id: 'dsl' });
    monaco.languages.setMonarchTokensProvider('dsl', dslLanguageDefinition);
    
    // 配置自动补全
    monaco.languages.registerCompletionItemProvider('dsl', {
      provideCompletionItems: (model, position) => {
        const suggestions = [
          {
            label: 'summary',
            kind: monaco.languages.CompletionItemKind.Keyword,
            insertText: 'summary ${1:variables} by ${2:TRT01A}\n  pattern ${3:pattern_name}\n  use ${4:ADSL}\n  population ${5:SAFFL}\n  title "${6:title}"\nend',
            insertTextRules: monaco.languages.CompletionItemInsertTextRule.InsertAsSnippet,
            documentation: '创建summary block'
          },
          {
            label: 'contrast',
            kind: monaco.languages.CompletionItemKind.Keyword,
            insertText: 'contrast ${1:variable} by ${2:TRT01A}\n  pattern ${3:pattern_name}\n  use ${4:ADEFF}\n  population ${5:EFFFL}\n  compare ${6:all_vs_control} reference "${7:Placebo}"\n  title "${8:title}"\nend',
            insertTextRules: monaco.languages.CompletionItemInsertTextRule.InsertAsSnippet,
            documentation: '创建contrast block'
          },
          // 更多补全项...
        ];
        
        return { suggestions };
      }
    });
    
    // 创建编辑器
    editorRef.current = monaco.editor.create(containerRef.current, {
      value: value,
      language: 'dsl',
      theme: 'vs-dark',
      readOnly: readOnly,
      minimap: { enabled: false },
      fontSize: 14,
      lineNumbers: 'on',
      automaticLayout: true,
    });
    
    // 监听变化
    editorRef.current.onDidChangeModelContent(() => {
      const newValue = editorRef.current?.getValue() || '';
      onChange(newValue);
    });
    
    return () => {
      editorRef.current?.dispose();
    };
  }, []);
  
  // 更新值
  useEffect(() => {
    if (editorRef.current && editorRef.current.getValue() !== value) {
      editorRef.current.setValue(value);
    }
  }, [value]);
  
  return (
    <Card title="DSL代码编辑器" style={{ height: '100%' }}>
      <div ref={containerRef} style={{ height }} />
    </Card>
  );
};
```

#### 生成页面

```typescript
// frontend/src/pages/Generation.tsx

import React, { useState } from 'react';
import { Row, Col, Button, Upload, message, Spin, Steps } from 'antd';
import { UploadOutlined, PlayCircleOutlined } from '@ant-design/icons';
import { DSLEditor } from '../components/DSLEditor';
import { TablePreview } from '../components/TablePreview';
import { AgentMonitor } from '../components/AgentMonitor';
import { useGeneration } from '../hooks/useGeneration';

export const GenerationPage: React.FC = () => {
  const [sapText, setSapText] = useState('');
  const [dslCode, setDslCode] = useState('');
  const [currentStep, setCurrentStep] = useState(0);
  
  const {
    generate,
    isGenerating,
    progress,
    result,
    error
  } = useGeneration();
  
  const handleUpload = (file: File) => {
    const reader = new FileReader();
    reader.onload = (e) => {
      const text = e.target?.result as string;
      setSapText(text);
      message.success('SAP文档上传成功');
    };
    reader.readAsText(file);
    return false; // 阻止自动上传
  };
  
  const handleGenerate = async () => {
    if (!sapText) {
      message.error('请先上传SAP文档');
      return;
    }
    
    try {
      const result = await generate({
        sap_text: sapText,
        user_id: 'current_user', // 从认证获取
      });
      
      setDslCode(result.dsl_code);
      message.success('DSL生成成功');
    } catch (err) {
      message.error('生成失败: ' + err.message);
    }
  };
  
  const steps = [
    { title: '文档理解', description: '提取表格规格' },
    { title: '语义映射', description: '匹配Pattern' },
    { title: 'DSL生成', description: '生成代码' },
    { title: '验证', description: '语法检查' },
    { title: '优化', description: '代码优化' },
    { title: '完成', description: '生成完成' },
  ];
  
  return (
    <div style={{ padding: '24px' }}>
      <Row gutter={[16, 16]}>
        {/* 步骤指示器 */}
        <Col span={24}>
          <Steps current={currentStep} items={steps} />
        </Col>
        
        {/* SAP上传区 */}
        <Col span={24}>
          <Upload
            beforeUpload={handleUpload}
            accept=".txt,.pdf,.docx"
            maxCount={1}
          >
            <Button icon={<UploadOutlined />}>上传SAP文档</Button>
          </Upload>
          
          <Button
            type="primary"
            icon={<PlayCircleOutlined />}
            onClick={handleGenerate}
            loading={isGenerating}
            style={{ marginLeft: '16px' }}
          >
            生成DSL
          </Button>
        </Col>
        
        {/* Agent监控 */}
        {isGenerating && (
          <Col span={24}>
            <AgentMonitor progress={progress} />
          </Col>
        )}
        
        {/* 编辑器和预览 */}
        <Col span={12}>
          <DSLEditor
            value={dslCode}
            onChange={setDslCode}
            height="600px"
          />
        </Col>
        
        <Col span={12}>
          <TablePreview dslCode={dslCode} />
        </Col>
      </Row>
    </div>
  );
};
```

---

## 四、部署方案

### 4.1 Docker Compose配置

```yaml
# docker/docker-compose.yml

version: '3.8'

services:
  # 后端服务
  backend:
    build:
      context: ../backend
      dockerfile: ../docker/backend.Dockerfile
    ports:
      - "8000:8000"
    environment:
      - DATABASE_URL=postgresql://user:pass@postgres:5432/clinical_dsl
      - WEAVIATE_URL=http://weaviate:8080
      - REDIS_URL=redis://redis:6379
      - QWEN_API_KEY=${QWEN_API_KEY}
      - LANGSMITH_API_KEY=${LANGSMITH_API_KEY}
    depends_on:
      - postgres
      - weaviate
      - redis
    volumes:
      - ../knowledge:/app/knowledge
    networks:
      - clinical-network
  
  # 前端服务
  frontend:
    build:
      context: ../frontend
      dockerfile: ../docker/frontend.Dockerfile
    ports:
      - "3000:80"
    depends_on:
      - backend
    networks:
      - clinical-network
  
  # PostgreSQL
  postgres:
    image: postgres:15-alpine
    environment:
      - POSTGRES_USER=user
      - POSTGRES_PASSWORD=pass
      - POSTGRES_DB=clinical_dsl
    ports:
      - "5432:5432"
    volumes:
      - postgres-data:/var/lib/postgresql/data
    networks:
      - clinical-network
  
  # Weaviate向量数据库
  weaviate:
    image: semitechnologies/weaviate:1.23.0
    ports:
      - "8080:8080"
    environment:
      - AUTHENTICATION_ANONYMOUS_ACCESS_ENABLED=true
      - PERSISTENCE_DATA_PATH=/var/lib/weaviate
      - DEFAULT_VECTORIZER_MODULE=none
      - ENABLE_MODULES=
      - CLUSTER_HOSTNAME=node1
    volumes:
      - weaviate-data:/var/lib/weaviate
    networks:
      - clinical-network
  
  # Redis
  redis:
    image: redis:7-alpine
    ports:
      - "6379:6379"
    volumes:
      - redis-data:/data
    networks:
      - clinical-network
  
  # Prometheus监控
  prometheus:
    image: prom/prometheus:latest
    ports:
      - "9090:9090"
    volumes:
      - ./prometheus.yml:/etc/prometheus/prometheus.yml
      - prometheus-data:/prometheus
    networks:
      - clinical-network
  
  # Grafana可视化
  grafana:
    image: grafana/grafana:latest
    ports:
      - "3001:3000"
    environment:
      - GF_SECURITY_ADMIN_PASSWORD=admin
    volumes:
      - grafana-data:/var/lib/grafana
    depends_on:
      - prometheus
    networks:
      - clinical-network

volumes:
  postgres-data:
  weaviate-data:
  redis-data:
  prometheus-data:
  grafana-data:

networks:
  clinical-network:
    driver: bridge
```

---

## 五、实施路线图

### 阶段1：基础设施（2周）

**Week 1:**
- ✅ 搭建项目结构
- ✅ 配置开发环境
- ✅ 实现ANTLR4 DSL Parser
- ✅ 搭建PostgreSQL + Weaviate + Redis

**Week 2:**
- ✅ 实现基础API框架（FastAPI）
- ✅ 实现前端框架（React + Monaco Editor）
- ✅ 配置Docker Compose
- ✅ 集成LangSmith监控

### 阶段2：核心Agent（4周）

**Week 3-4:**
- ✅ 实现文档理解Agent
- ✅ 实现语义映射Agent
- ✅ 构建Pattern Registry（5个核心patterns）
- ✅ 集成QWEN Max LLM

**Week 5-6:**
- ✅ 实现DSL生成Agent
- ✅ 实现验证Agent
- ✅ 实现优化Agent
- ✅ 构建LangGraph状态图

### 阶段3：知识库与工具（2周）

**Week 7:**
- ✅ 加载CDISC数据字典
- ✅ 构建RAG检索系统
- ✅ 准备Few-shot示例（50+）
- ✅ 实现验证规则引擎

**Week 8:**
- ✅ 实现表格渲染引擎
- ✅ 完善Pattern定义（15+）
- ✅ 构建历史案例库

### 阶段4：前端与集成（2周）

**Week 9:**
- ✅ 完善DSL编辑器（语法高亮、自动补全）
- ✅ 实现实时预览
- ✅ 实现WebSocket流式生成
- ✅ 实现Agent监控面板

**Week 10:**
- ✅ 实现审核工作台
- ✅ 实现历史记录管理
- ✅ 端到端集成测试

### 阶段5：测试与优化（2周）

**Week 11:**
- ✅ 单元测试（覆盖率>80%）
- ✅ 集成测试
- ✅ 性能优化
- ✅ 错误处理完善

**Week 12:**
- ✅ 用户验收测试
- ✅ 文档编写
- ✅ 部署准备
- ✅ 上线

---

## 六、关键成功因素

### 6.1 数据质量

**高质量Pattern定义**
- 每个pattern至少5个真实案例
- 清晰的必需/可选字段定义
- 完整的验证规则

**Few-shot示例库**
- 50+高质量SAP-DSL配对
- 覆盖常见表格类型
- 包含边界案例

### 6.2 LLM调优

**Prompt工程**
- 结构化输出格式
- 清晰的角色定义
- 充分的上下文

**温度控制**
- 文档理解：0.1（稳定）
- 语义映射：0.2（略有创造性）
- DSL生成：0.1（严格）

### 6.3 验证严格性

**多层验证**
- 语法 → 语义 → Pattern → 最佳实践
- 每层都有清晰的错误信息
- 提供修复建议

### 6.4 可观测性

**完整追踪**
- 每个Agent的输入/输出
- 决策依据记录
- 性能指标监控

### 6.5 人机协作

**合理的介入点**
- 低置信度自动标记
- 关键决策需确认
- 批量处理+逐个审核

---

## 七、风险与应对

| 风险 | 影响 | 概率 | 应对策略 |
|------|------|------|---------|
| LLM幻觉导致错误DSL | 高 | 中 | 多层验证+模板优先策略 |
| Pattern定义不完整 | 中 | 高 | 迭代完善+用户反馈 |
| 性能瓶颈 | 中 | 中 | 缓存+异步处理+批量优化 |
| CDISC标准更新 | 低 | 低 | 知识库版本管理 |
| 用户接受度 | 高 | 中 | 充分培训+渐进式推广 |

---

## 八、成


好的，继续完成方案：

---

## 八、成本估算

### 8.1 开发成本

| 角色 | 人数 | 周期 | 说明 |
|------|------|------|------|
| 后端工程师（Python） | 2 | 12周 | Agent开发、API、数据库 |
| 前端工程师（React） | 1 | 8周 | UI、编辑器、可视化 |
| 算法工程师 | 1 | 10周 | LLM调优、RAG、验证引擎 |
| 临床统计师 | 1 | 6周（兼职） | Pattern定义、验证规则 |
| 测试工程师 | 1 | 4周 | 测试、质量保证 |
| 项目经理 | 1 | 12周（兼职） | 协调、进度管理 |

**总人力：约 6人 × 3个月**

### 8.2 基础设施成本（月）

| 项目 | 配置 | 月成本（估算） |
|------|------|---------------|
| 云服务器 | 8核16G × 2台 | ¥1,200 |
| PostgreSQL | RDS 4核8G | ¥600 |
| Redis | 2G内存 | ¥200 |
| Weaviate | 自建或云服务 | ¥400 |
| 对象存储 | 100GB | ¥50 |
| 带宽 | 10Mbps | ¥300 |
| **小计** | | **¥2,750/月** |

### 8.3 LLM调用成本

**QWEN Max定价（参考）：**
- 输入：¥0.04/千tokens
- 输出：¥0.12/千tokens

**单次生成估算：**
- 文档理解：~2K tokens输入 + 1K输出 = ¥0.20
- 语义映射：~1K输入 + 0.5K输出 = ¥0.10
- DSL生成：~3K输入 + 0.5K输出 = ¥0.18
- **单表成本：约¥0.50**

**月度估算（假设生成1000张表）：**
- 1000表 × ¥0.50 = **¥500/月**

**优化策略：**
- 高置信度场景使用模板（节省70%）
- 实际月成本：约¥150-200

### 8.4 监控与运维

| 项目 | 月成本 |
|------|--------|
| LangSmith | $99 (约¥700) |
| 日志服务 | ¥200 |
| 告警服务 | ¥100 |
| **小计** | **¥1,000/月** |

### 8.5 总成本估算

**一次性开发成本：**
- 人力成本：根据团队薪资水平
- 基础设施搭建：¥10,000

**月度运营成本：**
- 基础设施：¥2,750
- LLM调用：¥200
- 监控运维：¥1,000
- **合计：约¥4,000/月**

**年度成本：约¥50,000**

---

## 九、性能指标与优化

### 9.1 目标性能指标

| 指标 | 目标值 | 说明 |
|------|--------|------|
| **准确率** | >90% | DSL语法正确率 |
| **Pattern匹配准确率** | >85% | 正确识别表格类型 |
| **端到端生成时间** | <30秒 | 单张表格 |
| **并发处理能力** | 50+ | 同时处理任务数 |
| **系统可用性** | 99.5% | 月度可用时间 |
| **人工审核率** | <20% | 需要人工介入的比例 |

### 9.2 性能优化策略

#### 缓存策略

```python
# 多层缓存
class CacheStrategy:
    """缓存策略"""
    
    # L1: 内存缓存（Redis）
    @cache(ttl=3600)
    async def get_pattern_definition(pattern_key: str):
        """Pattern定义缓存"""
        pass
    
    # L2: 相似SAP缓存
    @cache(ttl=86400, key_builder=similarity_key)
    async def get_similar_generation(sap_text: str):
        """相似SAP的生成结果缓存"""
        if similarity > 0.95:
            return cached_result.adapt(sap_text)
    
    # L3: LLM响应缓存
    @cache(ttl=604800)  # 7天
    async def llm_call(prompt: str, temperature: float):
        """LLM调用结果缓存"""
        pass
```

#### 批量处理

```python
# 批量生成优化
async def batch_generate(sap_documents: List[str]):
    """批量生成DSL"""
    
    # 1. 并行文档理解
    table_specs = await asyncio.gather(*[
        document_understanding_agent.extract(doc)
        for doc in sap_documents
    ])
    
    # 2. 批量Pattern匹配（向量化）
    all_specs = [spec for specs in table_specs for spec in specs]
    patterns = await batch_pattern_matching(all_specs)
    
    # 3. 分组生成（相同pattern一起）
    grouped = group_by_pattern(all_specs, patterns)
    
    results = []
    for pattern, specs in grouped.items():
        # 使用模板批量生成
        batch_results = await template_batch_generate(pattern, specs)
        results.extend(batch_results)
    
    return results
```

#### 异步处理

```python
# 使用Celery进行异步任务处理
from celery import Celery

celery_app = Celery('clinical_dsl', broker='redis://localhost:6379')

@celery_app.task
def generate_dsl_task(task_id: str, sap_text: str):
    """异步生成任务"""
    # 执行生成流程
    result = execute_generation(task_id, sap_text)
    
    # 通知前端（WebSocket）
    notify_completion(task_id, result)
    
    return result
```

#### 数据库优化

```sql
-- 关键索引
CREATE INDEX idx_tasks_user_status ON generation_tasks(user_id, status);
CREATE INDEX idx_tasks_created ON generation_tasks(created_at DESC);
CREATE INDEX idx_patterns_kind ON patterns(grammar_kind);

-- 分区表（按时间）
CREATE TABLE generation_tasks (
    id UUID PRIMARY KEY,
    user_id VARCHAR(50),
    status VARCHAR(20),
    created_at TIMESTAMP,
    ...
) PARTITION BY RANGE (created_at);

-- 物化视图（统计）
CREATE MATERIALIZED VIEW generation_stats AS
SELECT 
    DATE(created_at) as date,
    status,
    COUNT(*) as count,
    AVG(execution_time) as avg_time
FROM generation_tasks
GROUP BY DATE(created_at), status;
```

---

## 十、监控与告警

### 10.1 监控指标

#### 业务指标

```python
# Prometheus指标定义
from prometheus_client import Counter, Histogram, Gauge

# 生成请求计数
generation_requests = Counter(
    'dsl_generation_requests_total',
    'Total DSL generation requests',
    ['status', 'pattern']
)

# 生成耗时
generation_duration = Histogram(
    'dsl_generation_duration_seconds',
    'DSL generation duration',
    ['agent', 'pattern']
)

# Agent成功率
agent_success_rate = Gauge(
    'agent_success_rate',
    'Agent success rate',
    ['agent_name']
)

# LLM调用
llm_calls = Counter(
    'llm_calls_total',
    'Total LLM API calls',
    ['model', 'status']
)

# 人工审核率
human_review_rate = Gauge(
    'human_review_rate',
    'Percentage of generations requiring human review'
)
```

#### 系统指标

- CPU使用率
- 内存使用率
- 数据库连接数
- Redis命中率
- API响应时间
- 错误率

### 10.2 告警规则

```yaml
# prometheus/alerts.yml

groups:
  - name: clinical_dsl_alerts
    interval: 30s
    rules:
      # 生成失败率过高
      - alert: HighGenerationFailureRate
        expr: rate(dsl_generation_requests_total{status="failed"}[5m]) > 0.1
        for: 5m
        labels:
          severity: warning
        annotations:
          summary: "DSL生成失败率过高"
          description: "过去5分钟失败率超过10%"
      
      # Agent执行时间过长
      - alert: SlowAgentExecution
        expr: histogram_quantile(0.95, dsl_generation_duration_seconds) > 60
        for: 10m
        labels:
          severity: warning
        annotations:
          summary: "Agent执行时间过长"
          description: "95分位耗时超过60秒"
      
      # LLM调用失败
      - alert: LLMCallFailure
        expr: rate(llm_calls_total{status="error"}[5m]) > 0.05
        for: 5m
        labels:
          severity: critical
        annotations:
          summary: "LLM调用失败率过高"
          description: "QWEN API调用失败"
      
      # 人工审核率过高
      - alert: HighHumanReviewRate
        expr: human_review_rate > 0.3
        for: 1h
        labels:
          severity: info
        annotations:
          summary: "人工审核率过高"
          description: "超过30%的生成需要人工审核，可能需要优化"
```

### 10.3 LangSmith追踪

```python
# 集成LangSmith
from langsmith import Client
from langsmith.run_helpers import traceable

langsmith_client = Client(api_key=settings.LANGSMITH_API_KEY)

@traceable(
    run_type="chain",
    name="dsl_generation_pipeline",
    project_name="clinical-dsl-generator"
)
async def execute_generation_with_tracing(task_id: str, sap_text: str):
    """带追踪的生成流程"""
    
    # 每个Agent调用都会被追踪
    with langsmith_client.trace(
        name="document_understanding",
        inputs={"sap_text": sap_text}
    ) as run:
        table_specs = await document_understanding_agent.extract(sap_text)
        run.end(outputs={"table_specs": table_specs})
    
    with langsmith_client.trace(
        name="semantic_mapping",
        inputs={"table_specs": table_specs}
    ) as run:
        mapping = await semantic_mapping_agent.map(table_specs[0])
        run.end(outputs={"mapping": mapping})
    
    # ... 其他Agent
    
    return result
```

---

## 十一、安全与合规

### 11.1 数据安全

#### 敏感数据处理

```python
# 数据脱敏
class DataMasking:
    """敏感数据脱敏"""
    
    @staticmethod
    def mask_patient_data(text: str) -> str:
        """脱敏患者信息"""
        # 移除可能的患者标识符
        text = re.sub(r'\b\d{3}-\d{2}-\d{4}\b', '[MASKED_SSN]', text)
        text = re.sub(r'\b[A-Z]{2}\d{6}\b', '[MASKED_ID]', text)
        return text
    
    @staticmethod
    def mask_before_llm(sap_text: str) -> str:
        """发送到LLM前脱敏"""
        # 只保留统计相关信息
        masked = DataMasking.mask_patient_data(sap_text)
        return masked
```

#### 访问控制

```python
# RBAC权限控制
from enum import Enum

class Role(Enum):
    STATISTICIAN = "statistician"  # 统计师：生成+审核
    REVIEWER = "reviewer"          # 审核员：仅审核
    VIEWER = "viewer"              # 查看者：仅查看
    ADMIN = "admin"                # 管理员：全部权限

class Permission:
    """权限检查"""
    
    @staticmethod
    def can_generate(user: User) -> bool:
        return user.role in [Role.STATISTICIAN, Role.ADMIN]
    
    @staticmethod
    def can_review(user: User) -> bool:
        return user.role in [Role.STATISTICIAN, Role.REVIEWER, Role.ADMIN]
    
    @staticmethod
    def can_approve(user: User) -> bool:
        return user.role in [Role.STATISTICIAN, Role.ADMIN]
```

### 11.2 审计追踪

```python
# 完整的审计日志
class AuditLog:
    """审计日志"""
    
    @staticmethod
    async def log_generation(
        user_id: str,
        task_id: str,
        action: str,
        details: dict
    ):
        """记录生成操作"""
        await db.audit_logs.insert({
            "timestamp": datetime.now(),
            "user_id": user_id,
            "task_id": task_id,
            "action": action,  # generate, review, approve, reject
            "details": details,
            "ip_address": request.client.host,
            "user_agent": request.headers.get("user-agent")
        })
    
    @staticmethod
    async def get_audit_trail(task_id: str) -> List[dict]:
        """获取完整审计追踪"""
        return await db.audit_logs.find({"task_id": task_id}).to_list()
```

### 11.3 监管合规

#### 21 CFR Part 11合规

```python
# 电子签名
class ElectronicSignature:
    """电子签名（符合21 CFR Part 11）"""
    
    @staticmethod
    async def sign_dsl(
        dsl_code: str,
        user: User,
        password: str,
        meaning: str  # "Reviewed and Approved"
    ) -> dict:
        """对DSL进行电子签名"""
        
        # 验证用户密码
        if not verify_password(user, password):
            raise ValueError("密码错误")
        
        # 生成签名
        signature = {
            "signer_id": user.id,
            "signer_name": user.full_name,
            "timestamp": datetime.now().isoformat(),
            "meaning": meaning,
            "dsl_hash": hashlib.sha256(dsl_code.encode()).hexdigest(),
            "signature": generate_signature(user, dsl_code)
        }
        
        # 记录到不可变日志
        await immutable_log.append(signature)
        
        return signature
```

#### 版本控制

```python
# DSL版本管理
class DSLVersionControl:
    """DSL版本控制"""
    
    @staticmethod
    async def create_version(
        dsl_code: str,
        user_id: str,
        comment: str
    ) -> str:
        """创建新版本"""
        version = {
            "version_id": generate_uuid(),
            "dsl_code": dsl_code,
            "created_by": user_id,
            "created_at": datetime.now(),
            "comment": comment,
            "parent_version": get_current_version()
        }
        
        await db.dsl_versions.insert(version)
        return version["version_id"]
    
    @staticmethod
    async def compare_versions(v1: str, v2: str) -> dict:
        """比较两个版本"""
        version1 = await db.dsl_versions.find_one({"version_id": v1})
        version2 = await db.dsl_versions.find_one({"version_id": v2})
        
        # 生成diff
        diff = generate_diff(version1["dsl_code"], version2["dsl_code"])
        
        return {
            "v1": version1,
            "v2": version2,
            "diff": diff
        }
```

---

## 十二、扩展性设计

### 12.1 插件化架构

```python
# Agent插件系统
class AgentPlugin(ABC):
    """Agent插件基类"""
    
    @abstractmethod
    async def execute(self, input_data: dict) -> dict:
        """执行插件逻辑"""
        pass
    
    @abstractmethod
    def validate_input(self, input_data: dict) -> bool:
        """验证输入"""
        pass

class PluginRegistry:
    """插件注册表"""
    
    _plugins: Dict[str, AgentPlugin] = {}
    
    @classmethod
    def register(cls, name: str, plugin: AgentPlugin):
        """注册插件"""
        cls._plugins[name] = plugin
    
    @classmethod
    def get(cls, name: str) -> AgentPlugin:
        """获取插件"""
        return cls._plugins.get(name)

# 使用示例：自定义验证插件
class CustomValidationPlugin(AgentPlugin):
    """企业自定义验证规则"""
    
    async def execute(self, input_data: dict) -> dict:
        dsl_code = input_data["dsl_code"]
        
        # 企业特定规则
        errors = []
        if "CUSTOM_VAR" not in dsl_code:
            errors.append("必须包含CUSTOM_VAR变量")
        
        return {"valid": len(errors) == 0, "errors": errors}
    
    def validate_input(self, input_data: dict) -> bool:
        return "dsl_code" in input_data

# 注册
PluginRegistry.register("custom_validation", CustomValidationPlugin())
```

### 12.2 多租户支持

```python
# 租户隔离
class TenantContext:
    """租户上下文"""
    
    def __init__(self, tenant_id: str):
        self.tenant_id = tenant_id
        self.config = self._load_tenant_config()
    
    def _load_tenant_config(self) -> dict:
        """加载租户配置"""
        return {
            "patterns": f"knowledge/tenants/{self.tenant_id}/patterns",
            "rules": f"knowledge/tenants/{self.tenant_id}/rules",
            "templates": f"knowledge/tenants/{self.tenant_id}/templates",
            "branding": {...}
        }
    
    def get_pattern_registry(self) -> PatternRegistry:
        """获取租户专属Pattern库"""
        return PatternRegistry(self.config["patterns"])

# 租户中间件
@app.middleware("http")
async def tenant_middleware(request: Request, call_next):
    """提取租户信息"""
    tenant_id = request.headers.get("X-Tenant-ID")
    
    if not tenant_id:
        return JSONResponse(
            status_code=400,
            content={"error": "Missing tenant ID"}
        )
    
    # 设置租户上下文
    request.state.tenant = TenantContext(tenant_id)
    
    response = await call_next(request)
    return response
```

### 12.3 国际化支持

```python
# 多语言支持
class I18nSupport:
    """国际化支持"""
    
    def __init__(self, locale: str = "zh_CN"):
        self.locale = locale
        self.translations = self._load_translations()
    
    def translate_pattern(self, pattern_key: str) -> dict:
        """翻译Pattern定义"""
        pattern = PatternRegistry().get_pattern(pattern_key)
        
        return {
            "key": pattern["key"],
            "label": self.translations[pattern["label"]],
            "description": self.translations[pattern["description"]],
            # ... 其他字段
        }
    
    def translate_error(self, error_code: str) -> str:
        """翻译错误信息"""
        return self.translations.get(error_code, error_code)

# 支持的语言
SUPPORTED_LOCALES = ["zh_CN", "en_US", "ja_JP"]
```

---

## 十三、总结与建议

### 13.1 核心优势

1. **严格的质量保证**
   - 多层验证机制
   - Pattern驱动的生成
   - 完整的审计追踪

2. **高度可控**
   - 每个Agent独立可测
   - 清晰的状态转换
   - 人工介入点明确

3. **可扩展性强**
   - 插件化架构
   - 多租户支持
   - 易于添加新Pattern

4. **监管友好**
   - 符合21 CFR Part 11
   - 完整的版本控制
   - 电子签名支持

### 13.2 实施建议

**优先级排序：**

1. **P0（必须）**
   - 核心6个Agent
   - 5个高频Pattern
   - 基础验证引擎
   - 简单的前端界面

2. **P1（重要）**
   - 完整的15个Pattern
   - RAG知识检索
   - WebSocket实时生成
   - 监控告警

3. **P2（增强）**
   - 批量处理
   - 高级优化
   - 插件系统
   - 多租户

**快速启动建议：**

1. **Week 1-2：搭建骨架**
   - 先用简单的规则引擎替代LLM
   - 验证整体流程可行性
   - 快速迭代

2. **Week 3-4：集成LLM**
   - 逐个Agent接入QWEN
   - 调优Prompt
   - 对比规则引擎效果

3. **Week 5-6：完善验证**
   - 实现ANTLR Parser
   - 构建验证规则库
   - 提高准确率

4. **Week 7-8：用户测试**
   - 邀请统计师试用
   - 收集反馈
   - 快速修复

### 13.3 成功指标

**3个月目标：**
- ✅ 支持5种核心表格类型
- ✅ DSL准确率>85%
- ✅ 人工审核率<30%
- ✅ 端到端生成时间<30秒
- ✅ 10+真实项目验证

**6个月目标：**
- ✅ 支持15+表格类型
- ✅ DSL准确率>90%
- ✅ 人工审核率<20%
- ✅ 批量处理能力
- ✅ 50+项目使用

**12个月目标：**
- ✅ 覆盖90%常见表格
- ✅ DSL准确率>95%
- ✅ 人工审核率<15%
- ✅ 企业级部署
- ✅ 行业标准化

---

## 附录

### A. 技术选型对比

| 维度 | LangGraph | AutoGen | CrewAI | 自建 |
|------|-----------|---------|--------|------|
| 流程控制 | ⭐⭐⭐⭐⭐ | ⭐⭐⭐ | ⭐⭐⭐ | ⭐⭐⭐⭐⭐ |
| 状态管理 | ⭐⭐⭐⭐⭐ | ⭐⭐ | ⭐⭐⭐ | ⭐⭐⭐⭐ |
| 可观测性 | ⭐⭐⭐⭐⭐ | ⭐⭐⭐ | ⭐⭐ | ⭐⭐⭐ |
| 学习曲线 | ⭐⭐⭐ | ⭐⭐⭐⭐ | ⭐⭐⭐⭐⭐ | ⭐⭐ |
| 社区支持 | ⭐⭐⭐⭐ | ⭐⭐⭐⭐ | ⭐⭐⭐ | ⭐ |
| **推荐度** | **⭐⭐⭐⭐⭐** | ⭐⭐⭐ | ⭐⭐ | ⭐⭐⭐ |

**结论：LangGraph最适合本项目**

### B. 参考资源

- [LangGraph文档](https://langchain-ai.github.io/langgraph/)
- [ANTLR4教程](https://github.com/antlr/antlr4/blob/master/doc/index.md)
- [CDISC标准](https://www.cdisc.org/)
- [21 CFR Part 11](https://www.fda.gov/regulatory-information/search-fda-guidance-documents/part-11-electronic-records-electronic-signatures-scope-and-application)
- [通义千问API](https://help.aliyun.com/zh/dashscope/)

---

**方案完成！** 🎉

这是一个完整的、可落地的企业级多Agent DSL生成系统方案。涵盖了从架构设计、技术选型、实施路线到监控运维的全部内容。

需要我详细展开某个具体模块的实现代码吗？