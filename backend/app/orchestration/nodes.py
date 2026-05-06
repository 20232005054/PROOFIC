"""
LangGraph节点实现
"""

from typing import Dict, Any
from loguru import logger

from .state import AgentState
from app.agents.document_understanding import DocumentUnderstandingAgent
from app.agents.semantic_mapping import SemanticMappingAgent
from app.agents.dsl_generation import DSLGenerationAgent
from app.models.schemas import AgentProgress, AgentStatus


async def document_understanding_node(state: AgentState) -> Dict[str, Any]:
    """文档理解节点"""
    logger.info("执行文档理解节点")
    
    agent = DocumentUnderstandingAgent()
    
    try:
        result = await agent.execute({
            "sap_text": state["sap_text"]
        })
        
        # 更新状态
        state["table_spec"] = result["table_spec"]
        state["agent_trace"].append(AgentProgress(
            agent_name="DocumentUnderstanding",
            status=AgentStatus.COMPLETED,
            message="文档解析完成",
            data=result
        ))
        
    except Exception as e:
        logger.error(f"文档理解失败: {e}")
        state["error"] = str(e)
        state["agent_trace"].append(AgentProgress(
            agent_name="DocumentUnderstanding",
            status=AgentStatus.FAILED,
            message="文档解析失败",
            error=str(e)
        ))
    
    return state


async def semantic_mapping_node(state: AgentState) -> Dict[str, Any]:
    """语义映射节点"""
    logger.info("执行语义映射节点")
    
    agent = SemanticMappingAgent()
    
    try:
        result = await agent.execute({
            "table_spec": state["table_spec"]
        })
        
        state["semantic_mapping"] = result["semantic_mapping"]
        state["agent_trace"].append(AgentProgress(
            agent_name="SemanticMapping",
            status=AgentStatus.COMPLETED,
            message="语义映射完成",
            data=result
        ))
        
    except Exception as e:
        logger.error(f"语义映射失败: {e}")
        state["error"] = str(e)
        state["agent_trace"].append(AgentProgress(
            agent_name="SemanticMapping",
            status=AgentStatus.FAILED,
            message="语义映射失败",
            error=str(e)
        ))
    
    return state


async def dsl_generation_node(state: AgentState) -> Dict[str, Any]:
    """DSL生成节点"""
    logger.info("执行DSL生成节点")
    
    agent = DSLGenerationAgent()
    
    try:
        result = await agent.execute({
            "table_spec": state["table_spec"],
            "semantic_mapping": state["semantic_mapping"]
        })
        
        state["dsl_code"] = result["dsl_code"]
        state["validation_result"] = result["validation_result"]
        state["agent_trace"].append(AgentProgress(
            agent_name="DSLGeneration",
            status=AgentStatus.COMPLETED,
            message="DSL生成完成",
            data=result
        ))
        
    except Exception as e:
        logger.error(f"DSL生成失败: {e}")
        state["error"] = str(e)
        state["agent_trace"].append(AgentProgress(
            agent_name="DSLGeneration",
            status=AgentStatus.FAILED,
            message="DSL生成失败",
            error=str(e)
        ))
    
    return state


async def validation_node(state: AgentState) -> Dict[str, Any]:
    """验证节点"""
    logger.info("执行验证节点")
    
    # 检查验证结果
    validation_result = state.get("validation_result", {})
    
    if not validation_result.get("valid", False):
        logger.warning("DSL验证未通过，需要人工审核")
        state["requires_human_review"] = True
    
    state["agent_trace"].append(AgentProgress(
        agent_name="Validation",
        status=AgentStatus.COMPLETED,
        message="验证完成",
        data={"valid": validation_result.get("valid", False)}
    ))
    
    return state


async def human_review_node(state: AgentState) -> Dict[str, Any]:
    """人工审核节点"""
    logger.info("执行人工审核节点")
    
    # TODO: 实现人工审核逻辑
    # 1. 将任务标记为待审核
    # 2. 通知审核人员
    # 3. 等待审核结果
    
    state["agent_trace"].append(AgentProgress(
        agent_name="HumanReview",
        status=AgentStatus.COMPLETED,
        message="已提交人工审核",
        data={}
    ))
    
    return state
