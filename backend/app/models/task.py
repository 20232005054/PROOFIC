"""
任务模型
"""

from datetime import datetime
from typing import Optional, List, Dict, Any
from pydantic import BaseModel, Field


class TaskStatus:
    """任务状态"""
    PENDING = "pending"
    RUNNING = "running"
    COMPLETED = "completed"
    FAILED = "failed"


class AgentExecution(BaseModel):
    """Agent执行记录"""
    agent_name: str
    status: str
    message: str
    timestamp: datetime
    duration_ms: Optional[int] = None
    data: Optional[Dict[str, Any]] = None


class GenerationTask(BaseModel):
    """DSL生成任务"""
    task_id: str
    user_id: str
    status: str = TaskStatus.PENDING
    
    # 输入
    sap_text: str
    
    # 输出
    table_spec: Optional[Dict[str, Any]] = None
    semantic_mapping: Optional[Dict[str, Any]] = None
    dsl_code: Optional[str] = None
    validation_result: Optional[Dict[str, Any]] = None
    optimized_code: Optional[str] = None
    review_result: Optional[Dict[str, Any]] = None
    
    # 执行记录
    agent_executions: List[AgentExecution] = Field(default_factory=list)
    
    # 时间戳
    created_at: datetime = Field(default_factory=datetime.now)
    started_at: Optional[datetime] = None
    completed_at: Optional[datetime] = None
    
    # 错误信息
    error: Optional[str] = None
    
    class Config:
        json_encoders = {
            datetime: lambda v: v.isoformat()
        }


class TaskListResponse(BaseModel):
    """任务列表响应"""
    total: int
    tasks: List[GenerationTask]


class TaskDetailResponse(BaseModel):
    """任务详情响应"""
    task: GenerationTask
