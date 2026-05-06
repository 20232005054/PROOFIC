"""
测试重构后的DSL生成Agent
"""

import asyncio
import sys
import os

# 添加项目根目录到路径
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from app.agents.dsl_generation import DSLGenerationAgent


async def test_template_generation():
    """测试模板生成"""
    print("\n" + "="*60)
    print("测试1: 模板生成（baseline_characteristics）")
    print("="*60)
    
    agent = DSLGenerationAgent()
    
    input_data = {
        "table_spec": {
            "title": "Demographic and Baseline Characteristics",
            "table_type": "summary",
            "rows": ["age", "sex", "race"],
            "columns": ["treatment"],
            "statistics": ["n", "mean", "sd"]
        },
        "semantic_mapping": {
            "pattern_id": "baseline_characteristics",
            "pattern_name": "Baseline Characteristics",
            "confidence": 0.95
        }
    }
    
    result = await agent.execute(input_data)
    
    print(f"\n生成方法: {result['generation_method']}")
    print(f"验证结果: {result['validation_result']['valid']}")
    print(f"验证消息: {result['validation_result']['message']}")
    print(f"\n生成的DSL代码:\n{result['dsl_code']}")
    
    # 验证DSL代码包含必需元素
    dsl_code = result['dsl_code']
    assert "summary " in dsl_code, "缺少summary关键字"
    assert "use " in dsl_code, "缺少use关键字"
    assert "pattern " in dsl_code, "缺少pattern关键字"
    assert "title " in dsl_code, "缺少title关键字"
    assert "end" in dsl_code, "缺少end关键字"
    
    print("\n✅ 测试1通过")


async def test_llm_generation():
    """测试LLM生成"""
    print("\n" + "="*60)
    print("测试2: LLM生成（无Pattern匹配）")
    print("="*60)
    
    agent = DSLGenerationAgent()
    
    input_data = {
        "table_spec": {
            "title": "Adverse Events by System Organ Class",
            "table_type": "summary",
            "rows": ["AESOC", "AEDECOD"],
            "columns": ["treatment"],
            "statistics": ["n", "percent"]
        },
        "semantic_mapping": {
            "pattern_id": "ae_soc_pt_summary",
            "pattern_name": "Adverse Event SOC/PT Summary",
            "confidence": 0.88
        }
    }
    
    result = await agent.execute(input_data)
    
    print(f"\n生成方法: {result['generation_method']}")
    print(f"验证结果: {result['validation_result']['valid']}")
    print(f"验证消息: {result['validation_result']['message']}")
    print(f"\n生成的DSL代码:\n{result['dsl_code']}")
    
    # 验证DSL代码包含必需元素
    dsl_code = result['dsl_code']
    assert "use " in dsl_code, "缺少use关键字"
    assert "title " in dsl_code, "缺少title关键字"
    assert "end" in dsl_code, "缺少end关键字"
    
    print("\n✅ 测试2通过")


async def test_contrast_generation():
    """测试对比表格生成"""
    print("\n" + "="*60)
    print("测试3: 对比表格生成（change_from_baseline_contrast）")
    print("="*60)
    
    agent = DSLGenerationAgent()
    
    input_data = {
        "table_spec": {
            "title": "Change from Baseline in Efficacy Endpoints",
            "table_type": "contrast",
            "rows": ["CHG"],
            "columns": ["treatment"],
            "statistics": ["n", "mean", "sd", "diff", "p_value"]
        },
        "semantic_mapping": {
            "pattern_id": "change_from_baseline_contrast",
            "pattern_name": "Change from Baseline Contrast",
            "confidence": 0.92
        }
    }
    
    result = await agent.execute(input_data)
    
    print(f"\n生成方法: {result['generation_method']}")
    print(f"验证结果: {result['validation_result']['valid']}")
    print(f"验证消息: {result['validation_result']['message']}")
    print(f"\n生成的DSL代码:\n{result['dsl_code']}")
    
    # 验证DSL代码包含必需元素
    dsl_code = result['dsl_code']
    assert "contrast " in dsl_code, "缺少contrast关键字"
    assert "use " in dsl_code, "缺少use关键字"
    assert "pattern " in dsl_code, "缺少pattern关键字"
    assert "title " in dsl_code, "缺少title关键字"
    assert "end" in dsl_code, "缺少end关键字"
    
    print("\n✅ 测试3通过")


async def test_default_dsl():
    """测试默认DSL生成"""
    print("\n" + "="*60)
    print("测试4: 默认DSL生成（无Pattern）")
    print("="*60)
    
    agent = DSLGenerationAgent()
    
    input_data = {
        "table_spec": {
            "title": "Test Table",
            "table_type": "summary",
            "rows": [],
            "columns": [],
            "statistics": []
        },
        "semantic_mapping": {}
    }
    
    result = await agent.execute(input_data)
    
    print(f"\n生成方法: {result['generation_method']}")
    print(f"验证结果: {result['validation_result']['valid']}")
    print(f"验证消息: {result['validation_result']['message']}")
    print(f"\n生成的DSL代码:\n{result['dsl_code']}")
    
    # 验证DSL代码包含必需元素
    dsl_code = result['dsl_code']
    assert "use " in dsl_code, "缺少use关键字"
    assert "title " in dsl_code, "缺少title关键字"
    assert "end" in dsl_code, "缺少end关键字"
    
    # 验证不包含旧的伪DSL语法
    assert "population:" not in dsl_code, "包含旧的伪DSL语法（population:）"
    assert "grouping:" not in dsl_code, "包含旧的伪DSL语法（grouping:）"
    assert "variables:" not in dsl_code, "包含旧的伪DSL语法（variables:）"
    
    print("\n✅ 测试4通过")


async def main():
    """运行所有测试"""
    print("\n" + "="*60)
    print("DSL生成Agent重构测试")
    print("="*60)
    
    try:
        await test_template_generation()
        await test_llm_generation()
        await test_contrast_generation()
        await test_default_dsl()
        
        print("\n" + "="*60)
        print("✅ 所有测试通过！")
        print("="*60)
        
    except Exception as e:
        print(f"\n❌ 测试失败: {e}")
        import traceback
        traceback.print_exc()


if __name__ == "__main__":
    asyncio.run(main())
