"""
统一错误处理模块
"""

import asyncio
from typing import TypeVar, Callable, Any, Optional
from functools import wraps
from loguru import logger
from dashscope.common.error import (
    AuthenticationError,
    InvalidParameter,
    RequestFailure,
    ServiceUnavailableError,
    UnsupportedHTTPMethod,
)


T = TypeVar('T')


class AgentError(Exception):
    """Agent执行错误基类"""
    def __init__(self, message: str, agent_name: str, details: Optional[dict] = None):
        self.message = message
        self.agent_name = agent_name
        self.details = details or {}
        super().__init__(self.message)


class LLMError(AgentError):
    """LLM调用错误"""
    pass


class ValidationError(AgentError):
    """验证错误"""
    pass


class RetryableError(AgentError):
    """可重试的错误"""
    pass


def retry_on_failure(
    max_retries: int = 3,
    delay: float = 1.0,
    backoff: float = 2.0,
    exceptions: tuple = (Exception,)
):
    """
    重试装饰器
    
    Args:
        max_retries: 最大重试次数
        delay: 初始延迟（秒）
        backoff: 延迟倍数
        exceptions: 需要重试的异常类型
    """
    def decorator(func: Callable[..., T]) -> Callable[..., T]:
        @wraps(func)
        async def async_wrapper(*args, **kwargs) -> T:
            current_delay = delay
            last_exception = None
            
            for attempt in range(max_retries + 1):
                try:
                    return await func(*args, **kwargs)
                except exceptions as e:
                    last_exception = e
                    
                    if attempt < max_retries:
                        logger.warning(
                            f"Attempt {attempt + 1}/{max_retries} failed: {e}. "
                            f"Retrying in {current_delay}s..."
                        )
                        await asyncio.sleep(current_delay)
                        current_delay *= backoff
                    else:
                        logger.error(
                            f"All {max_retries} retry attempts failed. "
                            f"Last error: {e}"
                        )
            
            raise last_exception
        
        @wraps(func)
        def sync_wrapper(*args, **kwargs) -> T:
            current_delay = delay
            last_exception = None
            
            for attempt in range(max_retries + 1):
                try:
                    return func(*args, **kwargs)
                except exceptions as e:
                    last_exception = e
                    
                    if attempt < max_retries:
                        logger.warning(
                            f"Attempt {attempt + 1}/{max_retries} failed: {e}. "
                            f"Retrying in {current_delay}s..."
                        )
                        import time
                        time.sleep(current_delay)
                        current_delay *= backoff
                    else:
                        logger.error(
                            f"All {max_retries} retry attempts failed. "
                            f"Last error: {e}"
                        )
            
            raise last_exception
        
        # 判断是否是异步函数
        if asyncio.iscoroutinefunction(func):
            return async_wrapper
        else:
            return sync_wrapper
    
    return decorator


def handle_llm_error(func: Callable[..., T]) -> Callable[..., T]:
    """
    处理LLM调用错误的装饰器
    """
    @wraps(func)
    async def async_wrapper(*args, **kwargs) -> T:
        try:
            return await func(*args, **kwargs)
        except AuthenticationError as e:
            logger.error(f"LLM认证失败: {e}")
            raise LLMError(
                "API Key认证失败，请检查DASHSCOPE_API_KEY环境变量",
                agent_name=args[0].__class__.__name__ if args else "Unknown",
                details={"error_type": "AuthenticationError", "message": str(e)}
            )
        except InvalidParameter as e:
            logger.error(f"LLM参数错误: {e}")
            raise LLMError(
                "LLM调用参数错误",
                agent_name=args[0].__class__.__name__ if args else "Unknown",
                details={"error_type": "InvalidParameter", "message": str(e)}
            )
        except ServiceUnavailableError as e:
            logger.error(f"LLM服务不可用: {e}")
            raise RetryableError(
                "LLM服务暂时不可用，请稍后重试",
                agent_name=args[0].__class__.__name__ if args else "Unknown",
                details={"error_type": "ServiceUnavailableError", "message": str(e)}
            )
        except RequestFailure as e:
            logger.error(f"LLM请求失败: {e}")
            raise RetryableError(
                "LLM请求失败",
                agent_name=args[0].__class__.__name__ if args else "Unknown",
                details={"error_type": "RequestFailure", "message": str(e)}
            )
        except Exception as e:
            logger.error(f"LLM调用未知错误: {e}")
            raise LLMError(
                f"LLM调用失败: {str(e)}",
                agent_name=args[0].__class__.__name__ if args else "Unknown",
                details={"error_type": type(e).__name__, "message": str(e)}
            )
    
    @wraps(func)
    def sync_wrapper(*args, **kwargs) -> T:
        try:
            return func(*args, **kwargs)
        except AuthenticationError as e:
            logger.error(f"LLM认证失败: {e}")
            raise LLMError(
                "API Key认证失败，请检查DASHSCOPE_API_KEY环境变量",
                agent_name=args[0].__class__.__name__ if args else "Unknown",
                details={"error_type": "AuthenticationError", "message": str(e)}
            )
        except InvalidParameter as e:
            logger.error(f"LLM参数错误: {e}")
            raise LLMError(
                "LLM调用参数错误",
                agent_name=args[0].__class__.__name__ if args else "Unknown",
                details={"error_type": "InvalidParameter", "message": str(e)}
            )
        except ServiceUnavailableError as e:
            logger.error(f"LLM服务不可用: {e}")
            raise RetryableError(
                "LLM服务暂时不可用，请稍后重试",
                agent_name=args[0].__class__.__name__ if args else "Unknown",
                details={"error_type": "ServiceUnavailableError", "message": str(e)}
            )
        except RequestFailure as e:
            logger.error(f"LLM请求失败: {e}")
            raise RetryableError(
                "LLM请求失败",
                agent_name=args[0].__class__.__name__ if args else "Unknown",
                details={"error_type": "RequestFailure", "message": str(e)}
            )
        except Exception as e:
            logger.error(f"LLM调用未知错误: {e}")
            raise LLMError(
                f"LLM调用失败: {str(e)}",
                agent_name=args[0].__class__.__name__ if args else "Unknown",
                details={"error_type": type(e).__name__, "message": str(e)}
            )
    
    # 判断是否是异步函数
    if asyncio.iscoroutinefunction(func):
        return async_wrapper
    else:
        return sync_wrapper


def safe_execute(default_value: Any = None):
    """
    安全执行装饰器，捕获所有异常并返回默认值
    
    Args:
        default_value: 发生错误时返回的默认值
    """
    def decorator(func: Callable[..., T]) -> Callable[..., T]:
        @wraps(func)
        async def async_wrapper(*args, **kwargs) -> T:
            try:
                return await func(*args, **kwargs)
            except Exception as e:
                logger.error(f"Function {func.__name__} failed: {e}")
                return default_value
        
        @wraps(func)
        def sync_wrapper(*args, **kwargs) -> T:
            try:
                return func(*args, **kwargs)
            except Exception as e:
                logger.error(f"Function {func.__name__} failed: {e}")
                return default_value
        
        # 判断是否是异步函数
        if asyncio.iscoroutinefunction(func):
            return async_wrapper
        else:
            return sync_wrapper
    
    return decorator


def format_error_response(error: Exception, agent_name: str = "Unknown") -> dict:
    """
    格式化错误响应
    
    Args:
        error: 异常对象
        agent_name: Agent名称
        
    Returns:
        格式化的错误字典
    """
    if isinstance(error, AgentError):
        return {
            "success": False,
            "error": {
                "type": type(error).__name__,
                "message": error.message,
                "agent": error.agent_name,
                "details": error.details
            }
        }
    else:
        return {
            "success": False,
            "error": {
                "type": type(error).__name__,
                "message": str(error),
                "agent": agent_name,
                "details": {}
            }
        }
