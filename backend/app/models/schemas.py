"""
Pydantic数据模型定义
"""

from typing import Optional, List, Dict, Any
from pydantic import BaseModel, Field
from datetime import datetime
from enum import Enum


class AgentStatus(str, Enum):
    """Agent状态"""
    PENDING = "pending"
    RUNNING = "running"
    COMPLETED = "completed"
    FAILED = "failed"


class PatternType(str, Enum):
    """Pattern类型"""
    SUMMARY = "summary"
    CONTRAST = "contrast"
    MODEL = "model"
    LISTING = "listing"


# ============ 表格规格 ============

class TableSpec(BaseModel):
    """表格规格定义"""
    title: str = Field(..., description="表格标题")
    description: Optional[str] = Field(None, description="表格描述")
    table_type: str = Field(..., description="表格类型（如：demographics, efficacy）")
    rows: List[str] = Field(..., description="行变量列表")
    columns: List[str] = Field(..., description="列变量列表")
    statistics: List[str] = Field(..., description="统计量列表")
    filters: Optional[Dict[str, Any]] = Field(None, description="数据过滤条件")
    metadata: Optional[Dict[str, Any]] = Field(None, description="额外元数据")


# ============ 语义映射 ============

class SemanticMapping(BaseModel):
    """语义映射结果"""
    pattern: PatternType = Field(..., description="匹配的Pattern类型")
    pattern_key: str = Field(..., description="Pattern键名")
    confidence: float = Field(..., ge=0.0, le=1.0, description="匹配置信度")
    domain_slots: Dict[str, str] = Field(..., description="领域槽位映射")
    projection_preset: Optional[str] = Field(None, description="投影预设")
    reasoning: Optional[str] = Field(None, description="匹配推理过程")


# ============ DSL生成 ============

class DSLGenerationRequest(BaseModel):
    """DSL生成请求"""
    sap_text: str = Field(..., description="SAP文本内容")
    user_id: str = Field(..., description="用户ID")
    task_id: Optional[str] = Field(None, description="任务ID")
    enable_streaming: bool = Field(True, description="是否启用流式响应")


class DSLGenerationResponse(BaseModel):
    """DSL生成响应"""
    task_id: str = Field(..., description="任务ID")
    dsl_code: str = Field(..., description="生成的DSL代码")
    table_spec: TableSpec = Field(..., description="表格规格")
    semantic_mapping: SemanticMapping = Field(..., description="语义映射")
    validation_result: Optional["ValidationResponse"] = Field(None, description="验证结果")
    agent_trace: List["AgentProgress"] = Field([], description="Agent执行轨迹")
    created_at: datetime = Field(default_factory=datetime.now)


# ============ DSL验证 ============

class Diagnostic(BaseModel):
    """诊断信息"""
    severity: str = Field(..., description="严重程度：error/warning/info")
    message: str = Field(..., description="错误消息")
    line: Optional[int] = Field(None, description="行号")
    column: Optional[int] = Field(None, description="列号")
    code: Optional[str] = Field(None, description="错误代码")


class ValidationRequest(BaseModel):
    """验证请求"""
    dsl_code: str = Field(..., description="DSL代码")
    dataset_profiles: Optional[List[Dict[str, Any]]] = Field(None, description="数据集配置")


class ValidationResponse(BaseModel):
    """验证响应"""
    valid: bool = Field(..., description="是否验证通过")
    diagnostics: List[Diagnostic] = Field([], description="诊断信息列表")
    canonical: Optional[Dict[str, Any]] = Field(None, description="Canonical IR")
    document: Optional[Dict[str, Any]] = Field(None, description="DSL文档结构")


# ============ Proofic编译结果 ============

class CompileResult(BaseModel):
    """Proofic编译结果"""
    success: bool = Field(..., description="编译是否成功")
    diagnostics: List[Diagnostic] = Field([], description="诊断信息")
    canonical: Optional[Dict[str, Any]] = Field(None, description="Canonical IR")
    document: Optional[Dict[str, Any]] = Field(None, description="DSL文档")
    execution_time_ms: Optional[float] = Field(None, description="编译耗时（毫秒）")


# ============ Agent进度 ============

class AgentProgress(BaseModel):
    """Agent执行进度"""
    agent_name: str = Field(..., description="Agent名称")
    status: AgentStatus = Field(..., description="执行状态")
    message: str = Field(..., description="进度消息")
    data: Optional[Dict[str, Any]] = Field(None, description="中间数据")
    timestamp: datetime = Field(default_factory=datetime.now)
    error: Optional[str] = Field(None, description="错误信息")


# ============ WebSocket消息 ============

class WSMessage(BaseModel):
    """WebSocket消息"""
    type: str = Field(..., description="消息类型：progress/completed/error")
    data: Dict[str, Any] = Field(..., description="消息数据")
    timestamp: datetime = Field(default_factory=datetime.now)


# 更新前向引用
DSLGenerationResponse.model_rebuild()
