"""
LangGraph工作流定义
"""

from langgraph.graph import StateGraph, END
from loguru import logger

from .state import AgentState
from .nodes import (
    document_understanding_node,
    semantic_mapping_node,
    dsl_generation_node,
    validation_node,
    human_review_node,
)


def create_agent_graph() -> StateGraph:
    """创建Agent编排图"""
    
    # 创建状态图
    workflow = StateGraph(AgentState)
    
    # 添加节点
    workflow.add_node("document_understanding", document_understanding_node)
    workflow.add_node("semantic_mapping", semantic_mapping_node)
    workflow.add_node("dsl_generation", dsl_generation_node)
    workflow.add_node("validation", validation_node)
    workflow.add_node("human_review", human_review_node)
    
    # 定义边
    workflow.set_entry_point("document_understanding")
    
    workflow.add_edge("document_understanding", "semantic_mapping")
    workflow.add_edge("semantic_mapping", "dsl_generation")
    workflow.add_edge("dsl_generation", "validation")
    
    # 条件边：是否需要人工审核
    workflow.add_conditional_edges(
        "validation",
        should_review,
        {
            "review": "human_review",
            "end": END
        }
    )
    
    workflow.add_edge("human_review", END)
    
    logger.info("Agent编排图创建完成")
    
    return workflow.compile()


def should_review(state: AgentState) -> str:
    """判断是否需要人工审核"""
    if state.get("requires_human_review", False):
        return "review"
    return "end"
