"""
Agent基类
"""

from abc import ABC, abstractmethod
from typing import Any, Dict, Optional
from loguru import logger


class BaseAgent(ABC):
    """Agent基类"""
    
    def __init__(self, name: str):
        self.name = name
        logger.info(f"初始化Agent: {name}")
    
    @abstractmethod
    async def execute(self, input_data: Dict[str, Any]) -> Dict[str, Any]:
        """
        执行Agent任务
        
        Args:
            input_data: 输入数据
            
        Returns:
            Dict: 输出数据
        """
        pass
    
    async def on_error(self, error: Exception) -> Optional[Dict[str, Any]]:
        """
        错误处理
        
        Args:
            error: 异常对象
            
        Returns:
            Optional[Dict]: 错误恢复数据，None表示无法恢复
        """
        logger.error(f"Agent {self.name} 执行失败: {error}")
        return None
    
    def log_progress(self, message: str, data: Optional[Dict[str, Any]] = None):
        """记录进度"""
        logger.info(f"[{self.name}] {message}")
        if data:
            logger.debug(f"[{self.name}] 数据: {data}")
