# Clinical DSL Agent System - Backend

基于LangGraph的临床DSL多Agent生成系统后端服务。

## 技术栈

- **框架**: FastAPI 0.115+
- **LLM**: 通义千问 QWEN Max
- **编排**: LangGraph 0.2+
- **数据库**: PostgreSQL 15, Redis 7, Weaviate 1.23
- **Python**: 3.13+

## 项目结构

```
backend/
├── app/
│   ├── agents/              # Agent实现
│   │   ├── base.py          # Agent基类
│   │   ├── document_understanding.py
│   │   ├── semantic_mapping.py
│   │   └── dsl_generation.py
│   │
│   ├── orchestration/       # LangGraph编排
│   │   ├── state.py         # 状态定义
│   │   ├── graph.py         # 工作流图
│   │   └── nodes.py         # 节点实现
│   │
│   ├── tools/               # 工具模块
│   │   ├── proofic_client.py  # Proofic客户端
│   │   └── knowledge/         # 知识库工具
│   │
│   ├── api/                 # API路由
│   │   ├── health.py        # 健康检查
│   │   ├── generation.py    # DSL生成
│   │   └── validation.py    # DSL验证
│   │
│   ├── models/              # 数据模型
│   │   └── schemas.py       # Pydantic模型
│   │
│   ├── config/              # 配置管理
│   │   └── settings.py      # 应用配置
│   │
│   └── main.py              # 应用入口
│
├── tests/                   # 测试
├── venv/                    # 虚拟环境
├── requirements.txt         # 依赖列表
├── .env.example             # 环境变量示例
└── README.md
```

## 快速开始

### 1. 创建虚拟环境

```bash
# 使用Python 3.13
D:\python3.13.2\python.exe -m venv venv

# 激活虚拟环境
# Windows PowerShell
.\venv\Scripts\Activate.ps1

# Windows CMD
.\venv\Scripts\activate.bat

# Linux/Mac
source venv/bin/activate
```

### 2. 安装依赖

```bash
pip install -r requirements.txt
```

### 3. 配置环境变量

```bash
# 复制环境变量模板
cp .env.example .env

# 编辑.env文件，填入QWEN_API_KEY
```

### 4. 启动服务

```bash
# 开发模式（自动重载）
python -m app.main

# 或使用uvicorn
uvicorn app.main:app --reload --host 0.0.0.0 --port 8000
```

### 5. 访问API文档

打开浏览器访问：
- Swagger UI: http://localhost:8000/docs
- ReDoc: http://localhost:8000/redoc

## API端点

### 健康检查

```bash
GET /api/health
GET /api/ready
```

### DSL生成

```bash
# 同步接口
POST /api/generate
{
  "sap_text": "...",
  "user_id": "user123"
}

# WebSocket流式接口
WS /api/ws/generate
```

### DSL验证

```bash
POST /api/validate
{
  "dsl_code": "summary { ... }",
  "dataset_profiles": []
}

POST /api/compile
{
  "dsl_code": "summary { ... }",
  "dataset_profiles": []
}
```

## Agent工作流

```
SAP文本
  ↓
[文档理解Agent] → 提取表格规格
  ↓
[语义映射Agent] → 匹配DSL Pattern
  ↓
[DSL生成Agent] → 生成DSL代码
  ↓
[验证Agent] → Proofic验证
  ↓
[人工审核Agent] → 可选审核
  ↓
DSL代码输出
```

## 开发指南

### 添加新Agent

1. 在 `app/agents/` 创建新文件
2. 继承 `BaseAgent` 类
3. 实现 `execute()` 方法
4. 在 `app/orchestration/nodes.py` 添加节点
5. 在 `app/orchestration/graph.py` 添加到工作流

### 调用Proofic引擎

```python
from app.tools.proofic_client import ProoficClient

async with ProoficClient() as proofic:
    # 验证DSL
    result = await proofic.validate_dsl(dsl_code)
    
    # 编译DSL
    compile_result = await proofic.compile_dsl(dsl_code)
    
    # 渲染表格
    table = await proofic.render_table(canonical, result_atoms)
```

### 配置LLM

```python
from app.config.settings import settings

# 通义千问配置
api_key = settings.QWEN_API_KEY
model = settings.QWEN_MODEL  # qwen-max
temperature = settings.QWEN_TEMPERATURE  # 0.1
```

## 测试

```bash
# 运行所有测试
pytest

# 运行特定测试
pytest tests/test_agents.py

# 生成覆盖率报告
pytest --cov=app tests/
```

## Docker部署

```bash
# 启动所有服务
cd ../docker
docker-compose up -d

# 查看日志
docker-compose logs -f agent-service

# 停止服务
docker-compose down
```

## 环境变量

| 变量名 | 说明 | 默认值 |
|--------|------|--------|
| `QWEN_API_KEY` | 通义千问API密钥 | **必需** |
| `QWEN_MODEL` | LLM模型 | qwen-max |
| `PROOFIC_API_URL` | Proofic API地址 | http://localhost:3000 |
| `POSTGRES_HOST` | PostgreSQL主机 | localhost |
| `REDIS_HOST` | Redis主机 | localhost |
| `WEAVIATE_URL` | Weaviate地址 | http://localhost:8080 |
| `MAX_RETRIES` | 最大重试次数 | 3 |
| `DEBUG` | 调试模式 | true |

## 故障排查

### 问题1: 无法连接Proofic

**解决方案**: 确保Proofic服务正在运行
```bash
# 检查Proofic是否启动
curl http://localhost:3000/api/health
```

### 问题2: LLM调用失败

**解决方案**: 检查QWEN_API_KEY是否正确
```bash
# 验证API Key
echo $QWEN_API_KEY
```

### 问题3: 数据库连接失败

**解决方案**: 启动Docker服务
```bash
cd ../docker
docker-compose up -d postgres redis weaviate
```

## 下一步开发

- [ ] 实现LLM调用逻辑（QWEN Max）
- [ ] 实现Pattern Registry加载
- [ ] 实现RAG知识库检索
- [ ] 添加数据库模型和迁移
- [ ] 完善错误处理和重试机制
- [ ] 添加单元测试和集成测试
- [ ] 实现人工审核工作流
- [ ] 添加监控和日志

## 许可证

[待定]
