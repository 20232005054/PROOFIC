"""
DSL验证API
"""

from fastapi import APIRouter, HTTPException
from loguru import logger

from app.models.schemas import ValidationRequest, ValidationResponse
from app.tools.proofic_client import ProoficClient

router = APIRouter()


@router.post("/validate", response_model=ValidationResponse)
async def validate_dsl(request: ValidationRequest):
    """
    验证DSL代码
    """
    logger.info("收到DSL验证请求")
    
    try:
        # 使用Proofic客户端验证
        proofic = ProoficClient()
        result = await proofic.validate_dsl(
            dsl_code=request.dsl_code,
            dataset_profiles=request.dataset_profiles or []
        )
        
        return result
        
    except Exception as e:
        logger.error(f"验证失败: {e}")
        raise HTTPException(status_code=500, detail=f"验证失败: {str(e)}")


@router.post("/compile")
async def compile_dsl(request: ValidationRequest):
    """
    编译DSL代码（返回Canonical IR）
    """
    logger.info("收到DSL编译请求")
    
    try:
        proofic = ProoficClient()
        result = await proofic.compile_dsl(
            dsl_code=request.dsl_code,
            dataset_profiles=request.dataset_profiles or []
        )
        
        return result
        
    except Exception as e:
        logger.error(f"编译失败: {e}")
        raise HTTPException(status_code=500, detail=f"编译失败: {str(e)}")
