"""
数据库模型定义
"""

from datetime import datetime
from typing import Optional
from sqlalchemy import Column, String, Text, DateTime, JSON, Integer, Boolean, ForeignKey
from sqlalchemy.ext.declarative import declarative_base
from sqlalchemy.orm import relationship
import uuid


Base = declarative_base()


def generate_uuid():
    """生成UUID"""
    return str(uuid.uuid4())


class TaskModel(Base):
    """任务模型"""
    __tablename__ = "tasks"
    
    id = Column(String(36), primary_key=True, default=generate_uuid)
    sap_text = Column(Text, nullable=False)
    status = Column(String(20), nullable=False, default="pending")  # pending, running, completed, failed
    created_at = Column(DateTime, default=datetime.utcnow)
    updated_at = Column(DateTime, default=datetime.utcnow, onupdate=datetime.utcnow)
    completed_at = Column(DateTime, nullable=True)
    
    # 结果
    dsl_code = Column(Text, nullable=True)
    generation_method = Column(String(20), nullable=True)  # template, llm, default, fallback
    
    # 错误信息
    error_message = Column(Text, nullable=True)
    error_details = Column(JSON, nullable=True)
    
    # Agent执行记录
    agent_executions = relationship("AgentExecutionModel", back_populates="task", cascade="all, delete-orphan")
    
    def to_dict(self):
        """转换为字典"""
        return {
            "id": self.id,
            "sap_text": self.sap_text,
            "status": self.status,
            "created_at": self.created_at.isoformat() if self.created_at else None,
            "updated_at": self.updated_at.isoformat() if self.updated_at else None,
            "completed_at": self.completed_at.isoformat() if self.completed_at else None,
            "dsl_code": self.dsl_code,
            "generation_method": self.generation_method,
            "error_message": self.error_message,
            "error_details": self.error_details,
            "agent_executions": [exec.to_dict() for exec in self.agent_executions] if self.agent_executions else []
        }


class AgentExecutionModel(Base):
    """Agent执行记录模型"""
    __tablename__ = "agent_executions"
    
    id = Column(String(36), primary_key=True, default=generate_uuid)
    task_id = Column(String(36), ForeignKey("tasks.id"), nullable=False)
    agent_name = Column(String(50), nullable=False)
    status = Column(String(20), nullable=False, default="pending")  # pending, running, completed, failed
    started_at = Column(DateTime, default=datetime.utcnow)
    completed_at = Column(DateTime, nullable=True)
    duration_ms = Column(Integer, nullable=True)
    
    # 输入输出
    input_data = Column(JSON, nullable=True)
    output_data = Column(JSON, nullable=True)
    
    # 错误信息
    error_message = Column(Text, nullable=True)
    error_details = Column(JSON, nullable=True)
    
    # 进度日志
    progress_logs = Column(JSON, nullable=True)
    
    # 关系
    task = relationship("TaskModel", back_populates="agent_executions")
    
    def to_dict(self):
        """转换为字典"""
        return {
            "id": self.id,
            "task_id": self.task_id,
            "agent_name": self.agent_name,
            "status": self.status,
            "started_at": self.started_at.isoformat() if self.started_at else None,
            "completed_at": self.completed_at.isoformat() if self.completed_at else None,
            "duration_ms": self.duration_ms,
            "input_data": self.input_data,
            "output_data": self.output_data,
            "error_message": self.error_message,
            "error_details": self.error_details,
            "progress_logs": self.progress_logs
        }


class PatternModel(Base):
    """Pattern模型"""
    __tablename__ = "patterns"
    
    id = Column(String(50), primary_key=True)  # pattern_id
    name = Column(String(100), nullable=False)
    description = Column(Text, nullable=True)
    category = Column(String(50), nullable=False)  # summary, contrast, model, listing
    
    # Pattern定义
    template = Column(Text, nullable=True)
    required_variables = Column(JSON, nullable=True)
    optional_variables = Column(JSON, nullable=True)
    
    # 元数据
    version = Column(String(20), default="1.0.0")
    is_active = Column(Boolean, default=True)
    created_at = Column(DateTime, default=datetime.utcnow)
    updated_at = Column(DateTime, default=datetime.utcnow, onupdate=datetime.utcnow)
    
    # 使用统计
    usage_count = Column(Integer, default=0)
    success_count = Column(Integer, default=0)
    
    def to_dict(self):
        """转换为字典"""
        return {
            "id": self.id,
            "name": self.name,
            "description": self.description,
            "category": self.category,
            "template": self.template,
            "required_variables": self.required_variables,
            "optional_variables": self.optional_variables,
            "version": self.version,
            "is_active": self.is_active,
            "created_at": self.created_at.isoformat() if self.created_at else None,
            "updated_at": self.updated_at.isoformat() if self.updated_at else None,
            "usage_count": self.usage_count,
            "success_count": self.success_count
        }


class FewShotExampleModel(Base):
    """Few-shot示例模型"""
    __tablename__ = "few_shot_examples"
    
    id = Column(String(36), primary_key=True, default=generate_uuid)
    pattern_id = Column(String(50), nullable=False)
    
    # 示例内容
    description = Column(Text, nullable=False)
    dsl_code = Column(Text, nullable=False)
    
    # 元数据
    quality_score = Column(Integer, default=5)  # 1-10
    is_active = Column(Boolean, default=True)
    created_at = Column(DateTime, default=datetime.utcnow)
    updated_at = Column(DateTime, default=datetime.utcnow, onupdate=datetime.utcnow)
    
    # 使用统计
    usage_count = Column(Integer, default=0)
    
    def to_dict(self):
        """转换为字典"""
        return {
            "id": self.id,
            "pattern_id": self.pattern_id,
            "description": self.description,
            "dsl_code": self.dsl_code,
            "quality_score": self.quality_score,
            "is_active": self.is_active,
            "created_at": self.created_at.isoformat() if self.created_at else None,
            "updated_at": self.updated_at.isoformat() if self.updated_at else None,
            "usage_count": self.usage_count
        }
