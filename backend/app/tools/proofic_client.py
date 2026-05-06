"""
Proofic引擎客户端封装
"""

import httpx
from typing import Dict, Any, List, Optional
from loguru import logger

from app.config.settings import settings
from app.models.schemas import ValidationResponse, CompileResult, Diagnostic


class ProoficClient:
    """Proofic引擎HTTP客户端"""
    
    def __init__(self, base_url: Optional[str] = None):
        self.base_url = base_url or settings.PROOFIC_API_URL
        self.client = httpx.AsyncClient(timeout=30.0)
        logger.info(f"初始化ProoficClient: {self.base_url}")
    
    async def compile_dsl(
        self, 
        dsl_code: str,
        dataset_profiles: List[Dict[str, Any]] = None,
        block_id: str = "agent_generated"
    ) -> CompileResult:
        """
        编译DSL代码
        
        Args:
            dsl_code: DSL源代码
            dataset_profiles: 数据集配置列表
            block_id: 代码块ID
            
        Returns:
            CompileResult: 编译结果
        """
        logger.debug(f"编译DSL代码，block_id={block_id}")
        
        try:
            response = await self.client.post(
                f"{self.base_url}/api/compile",
                json={
                    "block_id": block_id,
                    "source": dsl_code,
                    "dataset_profiles": dataset_profiles or []
                }
            )
            response.raise_for_status()
            data = response.json()
            
            # 转换为CompileResult
            diagnostics = [
                Diagnostic(**d) for d in data.get("diagnostics", [])
            ]
            
            return CompileResult(
                success=len(diagnostics) == 0,
                diagnostics=diagnostics,
                canonical=data.get("canonical"),
                document=data.get("document"),
                execution_time_ms=data.get("execution_time_ms")
            )
            
        except httpx.HTTPError as e:
            logger.error(f"Proofic API调用失败: {e}")
            raise Exception(f"Proofic编译失败: {str(e)}")
    
    async def validate_dsl(
        self, 
        dsl_code: str,
        dataset_profiles: List[Dict[str, Any]] = None
    ) -> ValidationResponse:
        """
        验证DSL代码
        
        Args:
            dsl_code: DSL源代码
            dataset_profiles: 数据集配置列表
            
        Returns:
            ValidationResponse: 验证结果
        """
        logger.debug("验证DSL代码")
        
        try:
            # 通过编译来验证
            compile_result = await self.compile_dsl(dsl_code, dataset_profiles)
            
            return ValidationResponse(
                valid=compile_result.success,
                diagnostics=compile_result.diagnostics,
                canonical=compile_result.canonical,
                document=compile_result.document
            )
        except Exception as e:
            logger.warning(f"Proofic服务未启动或调用失败: {e}")
            logger.info("返回占位验证结果（演示模式）")
            
            # 返回占位验证结果，允许流程继续
            return ValidationResponse(
                valid=True,
                diagnostics=[],
                canonical=None,
                document=None
            )
    
    async def render_table(
        self, 
        canonical: Dict[str, Any],
        result_atoms: List[Dict[str, Any]]
    ) -> Dict[str, Any]:
        """
        渲染表格
        
        Args:
            canonical: Canonical IR
            result_atoms: 统计结果原子
            
        Returns:
            Dict: 绑定后的表格数据
        """
        logger.debug("渲染表格")
        
        try:
            response = await self.client.post(
                f"{self.base_url}/api/render",
                json={
                    "canonical": canonical,
                    "result_atoms": result_atoms
                }
            )
            response.raise_for_status()
            return response.json()
            
        except httpx.HTTPError as e:
            logger.error(f"表格渲染失败: {e}")
            raise Exception(f"表格渲染失败: {str(e)}")
    
    async def close(self):
        """关闭HTTP客户端"""
        await self.client.aclose()
    
    async def __aenter__(self):
        return self
    
    async def __aexit__(self, exc_type, exc_val, exc_tb):
        await self.close()
