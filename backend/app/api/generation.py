"""
DSL生成API - 集成优化和审核Agent
"""

from fastapi import APIRouter, WebSocket, WebSocketDisconnect, HTTPException
from loguru import logger
from datetime import datetime

from app.models.schemas import DSLGenerationRequest, DSLGenerationResponse, WSMessage
from app.models.task import TaskStatus
from app.agents.document_understanding import DocumentUnderstandingAgent
from app.agents.semantic_mapping import SemanticMappingAgent
from app.agents.dsl_generation import DSLGenerationAgent
from app.agents.optimization import OptimizationAgent
from app.agents.review import ReviewAgent
from app.tools.database_task_store import database_task_store

router = APIRouter()


@router.post("/generate", response_model=DSLGenerationResponse)
async def generate_dsl(request: DSLGenerationRequest):
    """生成DSL代码（同步接口）"""
    logger.info(f"收到DSL生成请求，用户: {request.user_id}")
    raise HTTPException(status_code=501, detail="功能开发中")


@router.websocket("/ws/generate")
async def generate_dsl_stream(websocket: WebSocket):
    """生成DSL代码（WebSocket流式接口）- 包含优化和审核"""
    await websocket.accept()
    logger.info("WebSocket连接已建立")
    
    task_id = None
    
    try:
        data = await websocket.receive_json()
        sap_text = data.get("sap_text", "")
        user_id = data.get("user_id", "unknown")
        
        # 创建任务
        task = database_task_store.create_task(sap_text=sap_text)
        task_id = task.id
        
        # 更新任务状态为运行中
        database_task_store.update_task(task_id, status=TaskStatus.RUNNING)
        
        logger.info(f"创建任务: {task_id}")
        
        # 1. 文档理解
        await websocket.send_json(WSMessage(
            type="progress",
            data={"agent": "document_understanding", "status": "running", "message": "正在解析SAP文档..."}
        ).model_dump(mode="json"))
        
        doc_agent = DocumentUnderstandingAgent()
        doc_result = await doc_agent.execute({"sap_text": sap_text})
        table_spec = doc_result["table_spec"]
        
        # 记录Agent执行
        database_task_store.add_agent_execution(
            task_id=task_id,
            agent_name="document_understanding",
            input_data={"sap_text": sap_text[:100] + "..."}
        )
        
        await websocket.send_json(WSMessage(
            type="progress",
            data={"agent": "document_understanding", "status": "completed", "message": f"文档解析完成"}
        ).model_dump(mode="json"))
        
        # 2. 语义映射
        await websocket.send_json(WSMessage(
            type="progress",
            data={"agent": "semantic_mapping", "status": "running", "message": "正在进行语义映射..."}
        ).model_dump(mode="json"))
        
        semantic_agent = SemanticMappingAgent()
        semantic_result = await semantic_agent.execute({"table_spec": table_spec})
        semantic_mapping = semantic_result["semantic_mapping"]
        
        # 记录Agent执行
        database_task_store.add_agent_execution(
            task_id=task_id,
            agent_name="semantic_mapping",
            input_data={"table_spec": table_spec}
        )
        
        await websocket.send_json(WSMessage(
            type="progress",
            data={"agent": "semantic_mapping", "status": "completed", "message": "语义映射完成"}
        ).model_dump(mode="json"))
        
        # 3. DSL生成
        await websocket.send_json(WSMessage(
            type="progress",
            data={"agent": "dsl_generation", "status": "running", "message": "正在生成DSL代码..."}
        ).model_dump(mode="json"))
        
        dsl_agent = DSLGenerationAgent()
        dsl_result = await dsl_agent.execute({"table_spec": table_spec, "semantic_mapping": semantic_mapping})
        dsl_code = dsl_result["dsl_code"]
        validation_result = dsl_result["validation_result"]
        
        # 更新任务DSL代码
        database_task_store.update_task(task_id, dsl_code=dsl_code)
        
        # 记录Agent执行
        database_task_store.add_agent_execution(
            task_id=task_id,
            agent_name="dsl_generation",
            input_data={"table_spec": table_spec, "semantic_mapping": semantic_mapping}
        )
        
        await websocket.send_json(WSMessage(
            type="progress",
            data={"agent": "dsl_generation", "status": "completed", "message": "DSL生成完成"}
        ).model_dump(mode="json"))
        
        # 4. 优化
        await websocket.send_json(WSMessage(
            type="progress",
            data={"agent": "optimization", "status": "running", "message": "正在优化DSL代码..."}
        ).model_dump(mode="json"))
        
        opt_agent = OptimizationAgent()
        opt_result = await opt_agent.execute({"dsl_code": dsl_code, "table_spec": table_spec})
        optimized_code = opt_result["optimized_code"]
        
        # 更新任务优化后的代码
        database_task_store.update_task(task_id, dsl_code=optimized_code)
        
        # 记录Agent执行
        database_task_store.add_agent_execution(
            task_id=task_id,
            agent_name="optimization",
            input_data={"dsl_code": dsl_code[:100] + "..."}
        )
        
        await websocket.send_json(WSMessage(
            type="progress",
            data={"agent": "optimization", "status": "completed", "message": f"优化完成，应用了{opt_result['optimization_count']}项优化"}
        ).model_dump(mode="json"))
        
        # 5. 审核
        await websocket.send_json(WSMessage(
            type="progress",
            data={"agent": "review", "status": "running", "message": "正在审核DSL代码..."}
        ).model_dump(mode="json"))
        
        review_agent = ReviewAgent()
        review_result = await review_agent.execute({
            "dsl_code": optimized_code,
            "validation_result": validation_result,
            "table_spec": table_spec
        })
        
        # 更新任务状态为完成
        database_task_store.update_task(
            task_id,
            status=TaskStatus.COMPLETED,
            generation_method="agent_pipeline"
        )
        
        # 记录Agent执行
        database_task_store.add_agent_execution(
            task_id=task_id,
            agent_name="review",
            input_data={"dsl_code": optimized_code[:100] + "..."}
        )
        
        await websocket.send_json(WSMessage(
            type="progress",
            data={"agent": "review", "status": "completed", "message": f"审核完成，质量评分: {review_result['quality_score']}/100"}
        ).model_dump(mode="json"))
        
        # 完成
        await websocket.send_json(WSMessage(
            type="completed",
            data={
                "task_id": task_id,
                "dsl_code": optimized_code,
                "validation_result": validation_result,
                "optimization_result": opt_result,
                "review_result": review_result
            }
        ).model_dump(mode="json"))
        
        logger.info(f"任务完成: {task_id}")
        
    except WebSocketDisconnect:
        logger.info("WebSocket连接已断开")
    except Exception as e:
        logger.error(f"WebSocket错误: {e}", exc_info=True)
        if task_id:
            database_task_store.update_task(
                task_id,
                status=TaskStatus.FAILED,
                error_message=str(e)
            )
        try:
            await websocket.send_json(WSMessage(type="error", data={"message": str(e)}).model_dump(mode="json"))
        except:
            pass
    finally:
        try:
            await websocket.close()
        except:
            pass
