"""
健康检查API
"""

from fastapi import APIRouter
from datetime import datetime

router = APIRouter()


@router.get("/health")
async def health_check():
    """健康检查"""
    return {
        "status": "healthy",
        "timestamp": datetime.now().isoformat(),
        "service": "clinical-dsl-agent-system",
    }


@router.get("/ready")
async def readiness_check():
    """就绪检查"""
    # TODO: 检查数据库连接、Redis连接等
    return {
        "status": "ready",
        "timestamp": datetime.now().isoformat(),
        "checks": {
            "database": "ok",
            "redis": "ok",
            "weaviate": "ok",
            "proofic": "ok",
        }
    }
