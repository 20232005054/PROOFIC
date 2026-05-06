"""
DSL生成API
"""

from fastapi import APIRouter, WebSocket, WebSocketDisconnect, HTTPException
from loguru import logger

from app.models.schemas import DSLGenerationRequest, DSLGenerationResponse, WSMessage
from app.agents.document_understanding import DocumentUnderstandingAgent
from app.agents.semantic_mapping import SemanticMappingAgent
from app.agents.dsl_generation import DSLGenerationAgent

router = APIRouter()


@router.post("/generate", response_model=DSLGenerationResponse)
async def generate_dsl(request: DSLGenerationRequest):
    """
    生成DSL代码（同步接口）
    """
    logger.info(f"收到DSL生成请求，用户: {request.user_id}")
    
    # TODO: 实现Agent编排逻辑
    raise HTTPException(status_code=501, detail="功能开发中")


@router.websocket("/ws/generate")
async def generate_dsl_stream(websocket: WebSocket):
    """
    生成DSL代码（WebSocket流式接口）
    """
    await websocket.accept()
    logger.info("WebSocket连接已建立")
    
    try:
        # 接收请求
        data = await websocket.receive_json()
        sap_text = data.get("sap_text", "")
        user_id = data.get("user_id", "unknown")
        
        logger.info(f"收到生成请求，用户: {user_id}, SAP长度: {len(sap_text)}")
        
        # 1. 文档理解Agent
        await websocket.send_json(WSMessage(
            type="progress",
            data={
                "agent": "document_understanding",
                "status": "running",
                "message": "正在解析SAP文档..."
            }
        ).model_dump(mode="json"))
        
        doc_agent = DocumentUnderstandingAgent()
        doc_result = await doc_agent.execute({"sap_text": sap_text})
        table_spec = doc_result["table_spec"]
        
        await websocket.send_json(WSMessage(
            type="progress",
            data={
                "agent": "document_understanding",
                "status": "completed",
                "message": f"文档解析完成，识别到表格: {table_spec.get('title', '未知')}"
            }
        ).model_dump(mode="json"))
        
        # 2. 语义映射Agent
        await websocket.send_json(WSMessage(
            type="progress",
            data={
                "agent": "semantic_mapping",
                "status": "running",
                "message": "正在进行语义映射..."
            }
        ).model_dump(mode="json"))
        
        semantic_agent = SemanticMappingAgent()
        semantic_result = await semantic_agent.execute({"table_spec": table_spec})
        semantic_mapping = semantic_result["semantic_mapping"]
        
        await websocket.send_json(WSMessage(
            type="progress",
            data={
                "agent": "semantic_mapping",
                "status": "completed",
                "message": f"语义映射完成，Pattern: {semantic_mapping.get('pattern', 'unknown')}"
            }
        ).model_dump(mode="json"))
        
        # 3. DSL生成Agent
        await websocket.send_json(WSMessage(
            type="progress",
            data={
                "agent": "dsl_generation",
                "status": "running",
                "message": "正在生成DSL代码..."
            }
        ).model_dump(mode="json"))
        
        dsl_agent = DSLGenerationAgent()
        dsl_result = await dsl_agent.execute({
            "table_spec": table_spec,
            "semantic_mapping": semantic_mapping
        })
        dsl_code = dsl_result["dsl_code"]
        validation_result = dsl_result["validation_result"]
        
        await websocket.send_json(WSMessage(
            type="progress",
            data={
                "agent": "dsl_generation",
                "status": "completed",
                "message": f"DSL生成完成，验证: {'通过' if validation_result.get('valid') else '失败'}"
            }
        ).model_dump(mode="json"))
        
        # 4. 验证Agent
        await websocket.send_json(WSMessage(
            type="progress",
            data={
                "agent": "validation",
                "status": "running",
                "message": "正在验证DSL代码..."
            }
        ).model_dump(mode="json"))
        
        is_valid = validation_result.get("valid", False)
        diagnostics = validation_result.get("diagnostics", [])
        
        await websocket.send_json(WSMessage(
            type="progress",
            data={
                "agent": "validation",
                "status": "completed",
                "message": f"验证完成，{'通过' if is_valid else f'发现{len(diagnostics)}个问题'}"
            }
        ).model_dump(mode="json"))
        
        # 发送完成消息
        await websocket.send_json(WSMessage(
            type="completed",
            data={
                "dsl_code": dsl_code,
                "validation_result": validation_result,
                "table_spec": table_spec,
                "semantic_mapping": semantic_mapping
            }
        ).model_dump(mode="json"))
        
        logger.info(f"DSL生成完成，用户: {user_id}")
        
    except WebSocketDisconnect:
        logger.info("WebSocket连接已断开")
    except Exception as e:
        logger.error(f"WebSocket错误: {e}", exc_info=True)
        try:
            await websocket.send_json(WSMessage(
                type="error",
                data={"message": str(e)}
            ).model_dump(mode="json"))
        except:
            pass
    finally:
        try:
            await websocket.close()
        except:
            pass
