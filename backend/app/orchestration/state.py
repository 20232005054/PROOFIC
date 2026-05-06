"""
LangGraph状态定义
"""

from typing import TypedDict, Optional, List, Dict, Any
from app.models.schemas import AgentProgress


class AgentState(TypedDict):
    """Agent编排状态"""
    
    # 输入
    sap_text: str
    user_id: str
    task_id: str
    
    # 中间结果
    table_spec: Optional[Dict[str, Any]]
    semantic_mapping: Optional[Dict[str, Any]]
    dsl_code: Optional[str]
    validation_result: Optional[Dict[str, Any]]
    
    # 执行轨迹
    agent_trace: List[AgentProgress]
    
    # 错误信息
    error: Optional[str]
    
    # 人工审核标志
    requires_human_review: bool
