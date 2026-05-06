"""
FastAPI主应用入口
"""

from fastapi import FastAPI
from fastapi.middleware.cors import CORSMiddleware
from loguru import logger

from app.config.settings import settings
from app.api import generation, validation, health, patterns, tasks

# 创建FastAPI应用
app = FastAPI(
    title=settings.APP_NAME,
    version=settings.APP_VERSION,
    debug=settings.DEBUG,
)

# CORS配置
app.add_middleware(
    CORSMiddleware,
    allow_origins=["*"],  # 生产环境需要限制
    allow_credentials=True,
    allow_methods=["*"],
    allow_headers=["*"],
)


@app.on_event("startup")
async def startup_event():
    """应用启动事件"""
    logger.info(f"🚀 {settings.APP_NAME} v{settings.APP_VERSION} 启动中...")
    logger.info(f"📝 日志级别: {settings.LOG_LEVEL}")
    logger.info(f"🔧 调试模式: {settings.DEBUG}")
    logger.info(f"🤖 LLM模型: {settings.QWEN_MODEL}")
    logger.info(f"🔗 Proofic API: {settings.PROOFIC_API_URL}")


@app.on_event("shutdown")
async def shutdown_event():
    """应用关闭事件"""
    logger.info("👋 应用正在关闭...")


# 注册路由
app.include_router(health.router, prefix="/api", tags=["健康检查"])
app.include_router(generation.router, prefix="/api", tags=["DSL生成"])
app.include_router(validation.router, prefix="/api", tags=["DSL验证"])
app.include_router(patterns.router, prefix="/api", tags=["Pattern Registry"])
app.include_router(tasks.router, prefix="/api", tags=["任务管理"])


@app.get("/")
async def root():
    """根路径"""
    return {
        "name": settings.APP_NAME,
        "version": settings.APP_VERSION,
        "status": "running",
        "docs": "/docs",
    }


if __name__ == "__main__":
    import uvicorn
    
    uvicorn.run(
        "app.main:app",
        host="0.0.0.0",
        port=settings.API_PORT,
        reload=settings.DEBUG,
        log_level=settings.LOG_LEVEL.lower(),
    )
