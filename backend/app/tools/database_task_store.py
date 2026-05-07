"""
数据库任务存储 - 使用PostgreSQL持久化
"""

from typing import List, Optional, Dict, Any
from datetime import datetime
from loguru import logger
from sqlalchemy.orm import Session

from app.database.connection import get_db
from app.models.database import TaskModel, AgentExecutionModel
from app.models.task import Task, AgentExecution


class DatabaseTaskStore:
    """数据库任务存储"""
    
    def create_task(self, sap_text: str) -> Task:
        """
        创建新任务
        
        Args:
            sap_text: SAP文本
            
        Returns:
            创建的任务对象
        """
        with get_db() as db:
            task_model = TaskModel(
                sap_text=sap_text,
                status="pending"
            )
            db.add(task_model)
            db.commit()
            db.refresh(task_model)
            
            logger.info(f"Created task: {task_model.id}")
            return self._model_to_task(task_model)
    
    def get_task(self, task_id: str) -> Optional[Task]:
        """
        获取任务
        
        Args:
            task_id: 任务ID
            
        Returns:
            任务对象，如果不存在返回None
        """
        with get_db() as db:
            task_model = db.query(TaskModel).filter(TaskModel.id == task_id).first()
            if not task_model:
                return None
            return self._model_to_task(task_model)
    
    def update_task(self, task_id: str, **kwargs) -> Optional[Task]:
        """
        更新任务
        
        Args:
            task_id: 任务ID
            **kwargs: 要更新的字段
            
        Returns:
            更新后的任务对象，如果不存在返回None
        """
        with get_db() as db:
            task_model = db.query(TaskModel).filter(TaskModel.id == task_id).first()
            if not task_model:
                return None
            
            # 更新字段
            for key, value in kwargs.items():
                if hasattr(task_model, key):
                    setattr(task_model, key, value)
            
            task_model.updated_at = datetime.utcnow()
            
            # 如果状态变为completed或failed，设置完成时间
            if kwargs.get("status") in ["completed", "failed"]:
                task_model.completed_at = datetime.utcnow()
            
            db.commit()
            db.refresh(task_model)
            
            logger.info(f"Updated task: {task_id}")
            return self._model_to_task(task_model)
    
    def list_tasks(self, limit: int = 100, offset: int = 0) -> List[Task]:
        """
        列出所有任务
        
        Args:
            limit: 返回数量限制
            offset: 偏移量
            
        Returns:
            任务列表
        """
        with get_db() as db:
            task_models = (
                db.query(TaskModel)
                .order_by(TaskModel.created_at.desc())
                .limit(limit)
                .offset(offset)
                .all()
            )
            return [self._model_to_task(model) for model in task_models]
    
    def delete_task(self, task_id: str) -> bool:
        """
        删除任务
        
        Args:
            task_id: 任务ID
            
        Returns:
            是否删除成功
        """
        with get_db() as db:
            task_model = db.query(TaskModel).filter(TaskModel.id == task_id).first()
            if not task_model:
                return False
            
            db.delete(task_model)
            db.commit()
            
            logger.info(f"Deleted task: {task_id}")
            return True
    
    def add_agent_execution(
        self,
        task_id: str,
        agent_name: str,
        input_data: Optional[Dict[str, Any]] = None
    ) -> AgentExecution:
        """
        添加Agent执行记录
        
        Args:
            task_id: 任务ID
            agent_name: Agent名称
            input_data: 输入数据
            
        Returns:
            Agent执行记录对象
        """
        with get_db() as db:
            execution_model = AgentExecutionModel(
                task_id=task_id,
                agent_name=agent_name,
                status="running",
                input_data=input_data,
                progress_logs=[]
            )
            db.add(execution_model)
            db.commit()
            db.refresh(execution_model)
            
            logger.info(f"Added agent execution: {agent_name} for task {task_id}")
            return self._model_to_execution(execution_model)
    
    def update_agent_execution(
        self,
        execution_id: str,
        **kwargs
    ) -> Optional[AgentExecution]:
        """
        更新Agent执行记录
        
        Args:
            execution_id: 执行记录ID
            **kwargs: 要更新的字段
            
        Returns:
            更新后的执行记录对象，如果不存在返回None
        """
        with get_db() as db:
            execution_model = db.query(AgentExecutionModel).filter(
                AgentExecutionModel.id == execution_id
            ).first()
            
            if not execution_model:
                return None
            
            # 更新字段
            for key, value in kwargs.items():
                if hasattr(execution_model, key):
                    setattr(execution_model, key, value)
            
            # 如果状态变为completed或failed，设置完成时间和计算持续时间
            if kwargs.get("status") in ["completed", "failed"]:
                execution_model.completed_at = datetime.utcnow()
                if execution_model.started_at:
                    duration = (execution_model.completed_at - execution_model.started_at).total_seconds() * 1000
                    execution_model.duration_ms = int(duration)
            
            db.commit()
            db.refresh(execution_model)
            
            return self._model_to_execution(execution_model)
    
    def get_task_executions(self, task_id: str) -> List[AgentExecution]:
        """
        获取任务的所有Agent执行记录
        
        Args:
            task_id: 任务ID
            
        Returns:
            Agent执行记录列表
        """
        with get_db() as db:
            execution_models = (
                db.query(AgentExecutionModel)
                .filter(AgentExecutionModel.task_id == task_id)
                .order_by(AgentExecutionModel.started_at)
                .all()
            )
            return [self._model_to_execution(model) for model in execution_models]
    
    def _model_to_task(self, model: TaskModel) -> Task:
        """将数据库模型转换为Task对象"""
        return Task(
            id=model.id,
            sap_text=model.sap_text,
            status=model.status,
            created_at=model.created_at,
            updated_at=model.updated_at,
            completed_at=model.completed_at,
            dsl_code=model.dsl_code,
            generation_method=model.generation_method,
            error_message=model.error_message,
            error_details=model.error_details,
            agent_executions=[]  # 按需加载
        )
    
    def _model_to_execution(self, model: AgentExecutionModel) -> AgentExecution:
        """将数据库模型转换为AgentExecution对象"""
        return AgentExecution(
            id=model.id,
            task_id=model.task_id,
            agent_name=model.agent_name,
            status=model.status,
            started_at=model.started_at,
            completed_at=model.completed_at,
            duration_ms=model.duration_ms,
            input_data=model.input_data,
            output_data=model.output_data,
            error_message=model.error_message,
            error_details=model.error_details,
            progress_logs=model.progress_logs or []
        )


# 全局实例
database_task_store = DatabaseTaskStore()
