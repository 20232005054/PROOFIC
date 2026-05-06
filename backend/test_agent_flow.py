"""
测试Agent工作流
"""

import asyncio
from app.agents.document_understanding import DocumentUnderstandingAgent
from app.agents.semantic_mapping import SemanticMappingAgent
from app.agents.dsl_generation import DSLGenerationAgent


async def test_agent_flow():
    """测试完整的Agent工作流"""
    
    # 示例SAP文本
    sap_text = """
    表格 14.1.1 人口统计学特征
    
    本表格展示ITT人群的基线人口统计学特征，包括年龄、性别、种族等变量。
    按治疗组（治疗组A、治疗组B、安慰剂组）进行分组。
    
    统计量包括：例数(n)、均值(mean)、标准差(sd)、中位数(median)、最小值(min)、最大值(max)。
    """
    
    print("=" * 60)
    print("测试Agent工作流")
    print("=" * 60)
    
    # 1. 文档理解Agent
    print("\n[1/3] 文档理解Agent")
    print("-" * 60)
    doc_agent = DocumentUnderstandingAgent()
    doc_result = await doc_agent.execute({"sap_text": sap_text})
    table_spec = doc_result["table_spec"]
    print(f"✅ 表格标题: {table_spec['title']}")
    print(f"✅ 表格类型: {table_spec['table_type']}")
    print(f"✅ 行变量: {', '.join(table_spec['rows'])}")
    print(f"✅ 列变量: {', '.join(table_spec['columns'])}")
    print(f"✅ 统计量: {', '.join(table_spec['statistics'])}")
    
    # 2. 语义映射Agent
    print("\n[2/3] 语义映射Agent")
    print("-" * 60)
    semantic_agent = SemanticMappingAgent()
    semantic_result = await semantic_agent.execute({"table_spec": table_spec})
    semantic_mapping = semantic_result["semantic_mapping"]
    print(f"✅ Pattern: {semantic_mapping['pattern']}")
    print(f"✅ Pattern Key: {semantic_mapping['pattern_key']}")
    print(f"✅ 置信度: {semantic_mapping['confidence']}")
    print(f"✅ 领域槽位: {semantic_mapping['domain_slots']}")
    
    # 3. DSL生成Agent
    print("\n[3/3] DSL生成Agent")
    print("-" * 60)
    dsl_agent = DSLGenerationAgent()
    dsl_result = await dsl_agent.execute({
        "table_spec": table_spec,
        "semantic_mapping": semantic_mapping
    })
    dsl_code = dsl_result["dsl_code"]
    validation_result = dsl_result["validation_result"]
    
    print(f"✅ DSL代码生成完成")
    print(f"✅ 验证结果: {'通过' if validation_result['valid'] else '失败'}")
    
    if validation_result.get("diagnostics"):
        print(f"⚠️  诊断信息: {len(validation_result['diagnostics'])} 个问题")
        for diag in validation_result["diagnostics"][:3]:
            print(f"   - {diag.get('message', '未知错误')}")
    
    print("\n生成的DSL代码:")
    print("-" * 60)
    print(dsl_code)
    print("-" * 60)
    
    print("\n✅ 测试完成！")


if __name__ == "__main__":
    asyncio.run(test_agent_flow())
