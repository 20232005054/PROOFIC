---
inclusion: auto
---

# Clinical DSL Agent System - 开发规范

## 核心原则

### 1. 职责分离
- **Python Agent**: 专注AI生成逻辑（LLM调用、编排、知识库）
- **Rust Proofic**: 专注DSL编译、验证、渲染、统计计算
- **前端**: 用户交互、实时预览、进度展示

### 2. 集成优先
- ✅ 复用Proofic已有能力，不重复造轮子
- ✅ 通过ProoficClient调用Rust引擎
- ✅ 共享Pattern Registry，避免双重维护

---

## Python后端规范

### Agent实现
```python
# 1. 继承BaseAgent
class MyAgent(BaseAgent):
    def __init__(self):
        super().__init__("AgentName")
    
    async def execute(self, input_data: Dict) -> Dict:
        self.log_progress("开始执行")
        # 实现逻辑
        return {"result": data}

# 2. 必须实现异步方法
# 3. 使用log_progress记录进度
# 4. 返回Dict格式结果
```

### Proofic集成
```python
# 1. 使用ProoficClient验证DSL
validation = await self.proofic.validate_dsl(dsl_code)

# 2. 验证失败时重试（最多3次）
if not validation.valid:
    dsl_code = await self._fix_with_llm(dsl_code, validation.diagnostics)

# 3. 不要自己实现DSL解析/验证
```

### LLM调用
```python
# 1. 使用统一的LLM客户端
from dashscope import Generation

# 2. 设置合理的参数
response = Generation.call(
    model='qwen-max',
    prompt=prompt,
    temperature=0.1,  # 低温度保证稳定性
    max_tokens=500
)

# 3. 处理错误和重试
# 4. 记录token使用量
```

### 数据模型
```python
# 1. 使用Pydantic定义所有数据结构
class MyModel(BaseModel):
    field: str = Field(..., description="说明")

# 2. 使用类型注解
# 3. 提供默认值和验证规则
```

---

## 前端规范

### 组件开发
```typescript
// 1. 使用React + TypeScript
// 2. 组件放在 apps/report-web/src/features/
// 3. 复用Proofic已有组件（CodeMirror编辑器等）

// 4. 新增Agent相关组件
features/
├── agent-generation/    # Agent生成功能
│   ├── SAPUploader.tsx
│   ├── AgentMonitor.tsx
│   └── GenerationPage.tsx
```

### Proofic WASM集成
```typescript
// 1. 使用ProoficWasmService封装
const proofic = new ProoficWasmService();
await proofic.init();

// 2. 实时编译和预览
const result = await proofic.compileDsl(dslCode);

// 3. 不要重复实现DSL解析
```

### WebSocket通信
```typescript
// 1. 用于Agent进度推送
const ws = new WebSocket('ws://localhost:8000/api/ws/generate');

// 2. 处理三种消息类型
// - progress: 进度更新
// - completed: 完成
// - error: 错误

// 3. 实现断线重连
```

---

## 文件组织

### 后端结构
```
backend/app/
├── agents/              # Agent实现（每个Agent一个文件）
├── orchestration/       # LangGraph编排（状态机）
├── tools/               # 工具类（ProoficClient等）
├── api/                 # FastAPI路由
├── models/              # Pydantic模型
└── config/              # 配置管理
```

### 前端结构
```
apps/report-web/src/
├── features/            # 功能模块
│   └── agent-generation/  # Agent相关功能
├── services/            # API客户端
│   ├── agentApi.ts
│   └── prooficWasm.ts
└── hooks/               # React Hooks
```

### 知识库
```
knowledge/
├── patterns/            # Pattern定义（YAML）
├── examples/            # Few-shot示例
└── rules/               # 验证规则
```

---

## 关键约束

### ❌ 禁止事项
1. **不要重复实现DSL解析器** - 使用Proofic
2. **不要重复实现验证引擎** - 使用Proofic
3. **不要重复实现渲染引擎** - 使用Proofic
4. **不要在前端暴露API Key** - 后端转发
5. **不要阻塞主线程** - 使用异步/WebSocket

### ✅ 必须遵守
1. **所有DSL验证通过Proofic** - 保证一致性
2. **Agent间传递结构化数据** - 不传整个对话历史
3. **错误必须可追溯** - 记录完整的Agent轨迹
4. **LLM调用必须有重试** - 处理网络/限流问题
5. **前端实时预览** - 使用Proofic WASM

---

## 测试要求

### 单元测试
```python
# 1. 每个Agent必须有测试
async def test_document_understanding_agent():
    agent = DocumentUnderstandingAgent()
    result = await agent.execute({"sap_text": "..."})
    assert "table_spec" in result

# 2. 测试覆盖率 > 80%
```

### 集成测试
```python
# 1. 测试完整的Agent工作流
# 2. 测试Proofic集成
# 3. 测试LLM调用（使用mock）
```

### 端到端测试
```typescript
// 1. 测试完整用户流程
// 2. 从SAP上传到DSL生成
// 3. 验证表格预览正确
```

---

## 性能要求

| 操作 | 目标时间 | 说明 |
|------|---------|------|
| DSL验证 | < 100ms | 使用Proofic |
| LLM生成 | < 5s | 单次调用 |
| 完整流程 | < 30s | 含3次重试 |
| 前端预览 | < 200ms | WASM编译 |

---

## 错误处理

### Agent错误
```python
# 1. 捕获并记录所有异常
try:
    result = await agent.execute(data)
except Exception as e:
    logger.error(f"Agent失败: {e}")
    state["error"] = str(e)

# 2. 提供有意义的错误信息
# 3. 支持人工介入
```

### Proofic验证错误
```python
# 1. 解析diagnostics
# 2. 提取错误位置和消息
# 3. 传递给LLM修复
# 4. 最多重试3次
```

---

## 日志规范

```python
# 1. 使用loguru
from loguru import logger

# 2. 记录关键步骤
logger.info("开始生成DSL")
logger.debug(f"输入数据: {data}")
logger.warning("验证失败，尝试修复")
logger.error(f"生成失败: {error}")

# 3. 包含上下文信息
# 4. 不记录敏感信息（API Key等）
```

---

## Git提交规范

```bash
# 格式: <type>(<scope>): <subject>

# type类型:
feat:     新功能
fix:      修复bug
refactor: 重构
docs:     文档
test:     测试
chore:    构建/工具

# 示例:
feat(agent): 实现文档理解Agent
fix(proofic): 修复DSL验证错误处理
refactor(llm): 统一LLM调用接口
```

---

## 文件创建规范

### ❌ 禁止随意创建的文件
1. **测试脚本** - 临时测试脚本不应提交到代码库
   - ❌ `test_*.py` 在根目录或backend根目录
   - ✅ 正式测试放在 `backend/tests/` 目录
   - ✅ 使用pytest框架编写规范测试

2. **说明文档** - 临时说明文档不应提交
   - ❌ `*_SUMMARY.md`, `*_PROGRESS.md`, `NEXT_STEPS.md`
   - ❌ 根目录的临时markdown文件
   - ✅ 正式文档放在 `docs/` 目录
   - ✅ 项目说明更新 `README.md`

3. **测试结果文件** - 测试输出不应提交
   - ❌ `test_results.json`, `*.log`, `*.tmp`
   - ✅ 添加到 `.gitignore`

### ✅ 允许创建的文件
1. **正式测试** - `backend/tests/test_*.py`
2. **正式文档** - `docs/*.md`
3. **配置文件** - `.env.example`, `config.yaml`
4. **源代码** - `app/`, `src/` 下的代码文件

### 清理原则
- 开发过程中的临时文件应及时删除
- 提交前检查是否有临时文件
- 使用 `.gitignore` 忽略临时文件

---

## 配置管理

```python
# 1. 使用Pydantic Settings
from app.config.settings import settings

# 2. 环境变量优先
QWEN_API_KEY=xxx  # .env文件

# 3. 敏感信息不提交
# 4. 提供.env.example模板
```

---

## 部署检查清单

- [ ] 所有测试通过
- [ ] Proofic编译检查通过（cargo check）
- [ ] WASM模块已编译
- [ ] 环境变量已配置
- [ ] 数据库连接正常
- [ ] Redis连接正常
- [ ] LLM调用测试通过
- [ ] 前端构建成功
- [ ] Docker镜像构建成功

---

**记住**: Python做AI，Rust做编译，前端做交互。各司其职，不要越界！
