"""
数据库连接管理
"""

from sqlalchemy import create_engine
from sqlalchemy.orm import sessionmaker, Session
from sqlalchemy.pool import QueuePool
from contextlib import contextmanager
from typing import Generator
from loguru import logger

from app.config.settings import settings
from app.models.database import Base


# 创建数据库引擎
engine = create_engine(
    settings.DATABASE_URL,
    poolclass=QueuePool,
    pool_size=5,
    max_overflow=10,
    pool_pre_ping=True,  # 连接前检查
    echo=settings.DEBUG,  # 开发环境打印SQL
    connect_args={
        "client_encoding": "utf8"  # 设置客户端编码为UTF-8
    }
)

# 创建会话工厂
SessionLocal = sessionmaker(autocommit=False, autoflush=False, bind=engine)


def init_db():
    """初始化数据库（创建所有表）"""
    try:
        Base.metadata.create_all(bind=engine)
        logger.info("Database initialized successfully")
    except Exception as e:
        logger.error(f"Failed to initialize database: {e}")
        raise


def drop_db():
    """删除所有表（谨慎使用！）"""
    try:
        Base.metadata.drop_all(bind=engine)
        logger.warning("All database tables dropped")
    except Exception as e:
        logger.error(f"Failed to drop database tables: {e}")
        raise


@contextmanager
def get_db() -> Generator[Session, None, None]:
    """
    获取数据库会话（上下文管理器）
    
    使用方法:
        with get_db() as db:
            # 使用db进行数据库操作
            pass
    """
    db = SessionLocal()
    try:
        yield db
        db.commit()
    except Exception as e:
        db.rollback()
        logger.error(f"Database session error: {e}")
        raise
    finally:
        db.close()


def get_db_session() -> Session:
    """
    获取数据库会话（用于依赖注入）
    
    使用方法（FastAPI）:
        @app.get("/")
        def read_root(db: Session = Depends(get_db_session)):
            # 使用db进行数据库操作
            pass
    """
    db = SessionLocal()
    try:
        return db
    except Exception as e:
        db.close()
        raise
