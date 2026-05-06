"""
任务存储 - 简单的内存存储
"""

from typing import Dict, List, Optional
from datetime import datetime
from loguru import logger

from app.models.task import GenerationTask, TaskStatus


class TaskStore:
    """任务存储（内存实现）"""
    
    def __init__(self):
        self.tasks: Dict[str, GenerationTask] = {}
        logger.info("初始化TaskStore（内存模式）")
    
    def create_task(self, task: GenerationTask) -> GenerationTask:
        """创建任务"""
        self.tasks[task.task_id] = task
        logger.info(f"创建任务: {task.task_id}")
        return task
    
    def get_task(self, task_id: str) -> Optional[GenerationTask]:
        """获取任务"""
        return self.tasks.get(task_id)
    
    def update_task(self, task_id: str, task: GenerationTask) -> Optional[GenerationTask]:
        """更新任务"""
        if task_id in self.tasks:
            self.tasks[task_id] = task
            logger.debug(f"更新任务: {task_id}")
            return task
        return None
    
    def delete_task(self, task_id: str) -> bool:
        """删除任务"""
        if task_id in self.tasks:
            del self.tasks[task_id]
            logger.info(f"删除任务: {task_id}")
            return True
        return False
    
    def list_tasks(
        self,
        user_id: Optional[str] = None,
        status: Optional[str] = None,
        limit: int = 50,
        offset: int = 0
    ) -> List[GenerationTask]:
        """列出任务"""
        tasks = list(self.tasks.values())
        
        # 过滤
        if user_id:
            tasks = [t for t in tasks if t.user_id == user_id]
        if status:
            tasks = [t for t in tasks if t.status == status]
        
        # 排序（最新的在前）
        tasks.sort(key=lambda t: t.created_at, reverse=True)
        
        # 分页
        return tasks[offset:offset + limit]
    
    def count_tasks(
        self,
        user_id: Optional[str] = None,
        status: Optional[str] = None
    ) -> int:
        """统计任务数"""
        tasks = list(self.tasks.values())
        
        if user_id:
            tasks = [t for t in tasks if t.user_id == user_id]
        if status:
            tasks = [t for t in tasks if t.status == status]
        
        return len(tasks)


# 全局单例
task_store = TaskStore()
