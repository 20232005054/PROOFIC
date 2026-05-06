"""数据模型"""

from .schemas import (
    TableSpec,
    SemanticMapping,
    DSLGenerationRequest,
    DSLGenerationResponse,
    ValidationRequest,
    ValidationResponse,
    CompileResult,
    AgentProgress,
)

__all__ = [
    "TableSpec",
    "SemanticMapping",
    "DSLGenerationRequest",
    "DSLGenerationResponse",
    "ValidationRequest",
    "ValidationResponse",
    "CompileResult",
    "AgentProgress",
]
