"""
应用配置管理
"""

from pydantic_settings import BaseSettings, SettingsConfigDict
from pathlib import Path


class Settings(BaseSettings):
    """应用配置"""
    
    # 基础配置
    APP_NAME: str = "Clinical DSL Agent System"
    APP_VERSION: str = "0.1.0"
    DEBUG: bool = True
    LOG_LEVEL: str = "INFO"
    API_PORT: int = 8000
    
    # 通义千问配置
    QWEN_API_KEY: str
    QWEN_MODEL: str = "qwen-max"
    QWEN_TEMPERATURE: float = 0.1
    
    # Proofic引擎配置
    PROOFIC_API_URL: str = "http://localhost:3000"
    PROOFIC_WASM_PATH: str = "../apps/report-web/public/wasm"
    
    # PostgreSQL配置
    POSTGRES_HOST: str = "localhost"
    POSTGRES_PORT: int = 5432
    POSTGRES_DB: str = "clinical_dsl"
    POSTGRES_USER: str = "postgres"
    POSTGRES_PASSWORD: str = "postgres"
    
    @property
    def postgres_url(self) -> str:
        """PostgreSQL连接URL（异步）"""
        return (
            f"postgresql+asyncpg://{self.POSTGRES_USER}:{self.POSTGRES_PASSWORD}"
            f"@{self.POSTGRES_HOST}:{self.POSTGRES_PORT}/{self.POSTGRES_DB}"
        )
    
    @property
    def DATABASE_URL(self) -> str:
        """PostgreSQL连接URL（同步）"""
        from urllib.parse import quote_plus
        # URL编码密码，避免特殊字符问题
        password = quote_plus(self.POSTGRES_PASSWORD)
        return (
            f"postgresql://{self.POSTGRES_USER}:{password}"
            f"@{self.POSTGRES_HOST}:{self.POSTGRES_PORT}/{self.POSTGRES_DB}"
        )
    
    # Redis配置
    REDIS_HOST: str = "localhost"
    REDIS_PORT: int = 6379
    REDIS_DB: int = 0
    REDIS_PASSWORD: str = ""
    
    @property
    def redis_url(self) -> str:
        """Redis连接URL"""
        if self.REDIS_PASSWORD:
            return f"redis://:{self.REDIS_PASSWORD}@{self.REDIS_HOST}:{self.REDIS_PORT}/{self.REDIS_DB}"
        return f"redis://{self.REDIS_HOST}:{self.REDIS_PORT}/{self.REDIS_DB}"
    
    # Weaviate配置
    WEAVIATE_URL: str = "http://localhost:8080"
    WEAVIATE_API_KEY: str = ""
    
    # Agent配置
    MAX_RETRIES: int = 3
    TIMEOUT_SECONDS: int = 300
    ENABLE_HUMAN_REVIEW: bool = True
    
    # 知识库路径
    KNOWLEDGE_BASE_PATH: str = "../knowledge"
    PATTERN_REGISTRY_PATH: str = "../knowledge/patterns"
    
    model_config = SettingsConfigDict(
        env_file=".env",
        env_file_encoding="utf-8",
        case_sensitive=True,
    )


# 全局配置实例
settings = Settings()
