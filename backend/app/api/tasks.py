"""
任务管理API
"""

from fastapi import APIRouter, HTTPException, Query
from typing import Optional
from loguru import logger

from app.models.task import TaskListResponse, TaskDetailResponse
from app.tools.database_task_store import database_task_store

router = APIRouter()


@router.get("/tasks", response_model=TaskListResponse)
async def list_tasks(
    status: Optional[str] = Query(None, description="状态过滤"),
    limit: int = Query(50, ge=1, le=100, description="每页数量"),
    offset: int = Query(0, ge=0, description="偏移量")
):
    """
    获取任务列表
    
    Query Parameters:
    - status: 按状态过滤 (pending/running/completed/failed)
    - limit: 每页数量 (1-100)
    - offset: 偏移量
    """
    try:
        tasks = database_task_store.list_tasks(limit=limit, offset=offset)
        
        # 如果有状态过滤，在内存中过滤
        if status:
            tasks = [t for t in tasks if t.status == status]
        
        total = len(tasks)
        
        return TaskListResponse(total=total, tasks=tasks)
    except Exception as e:
        logger.error(f"获取任务列表失败: {e}")
        raise HTTPException(status_code=500, detail=str(e))


@router.get("/tasks/{task_id}", response_model=TaskDetailResponse)
async def get_task(task_id: str):
    """获取任务详情"""
    try:
        task = database_task_store.get_task(task_id)
        if not task:
            raise HTTPException(status_code=404, detail=f"Task '{task_id}' not found")
        
        # 加载Agent执行记录
        task.agent_executions = database_task_store.get_task_executions(task_id)
        
        return TaskDetailResponse(task=task)
    except HTTPException:
        raise
    except Exception as e:
        logger.error(f"获取任务详情失败: {e}")
        raise HTTPException(status_code=500, detail=str(e))


@router.delete("/tasks/{task_id}")
async def delete_task(task_id: str):
    """删除任务"""
    try:
        success = database_task_store.delete_task(task_id)
        if not success:
            raise HTTPException(status_code=404, detail=f"Task '{task_id}' not found")
        
        return {"message": "Task deleted successfully"}
    except HTTPException:
        raise
    except Exception as e:
        logger.error(f"删除任务失败: {e}")
        raise HTTPException(status_code=500, detail=str(e))


@router.get("/tasks/stats/summary")
async def get_task_stats():
    """获取任务统计"""
    try:
        tasks = database_task_store.list_tasks(limit=1000)
        
        total = len(tasks)
        pending = len([t for t in tasks if t.status == "pending"])
        running = len([t for t in tasks if t.status == "running"])
        completed = len([t for t in tasks if t.status == "completed"])
        failed = len([t for t in tasks if t.status == "failed"])
        
        return {
            "total": total,
            "by_status": {
                "pending": pending,
                "running": running,
                "completed": completed,
                "failed": failed
            }
        }
    except Exception as e:
        logger.error(f"获取任务统计失败: {e}")
        raise HTTPException(status_code=500, detail=str(e))
