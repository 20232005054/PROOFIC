"""
测试Few-shot示例加载器
"""

from app.tools.few_shot_loader import (
    few_shot_loader,
    get_few_shot_examples,
    format_few_shot_prompt
)


def test_load_examples():
    """测试加载示例"""
    print("=" * 60)
    print("测试加载Few-shot示例")
    print("=" * 60)
    
    print(f"\n总示例数: {len(few_shot_loader.examples)}")
    print(f"Pattern列表: {few_shot_loader.get_pattern_list()}")
    
    print("\n✅ 加载示例测试完成！")


def test_get_by_pattern():
    """测试按Pattern获取示例"""
    print("\n" + "=" * 60)
    print("测试按Pattern获取示例")
    print("=" * 60)
    
    # 测试几个Pattern
    test_patterns = [
        "baseline_characteristics",
        "all_vs_control_contrast",
        "adverse_event_overview"
    ]
    
    for pattern in test_patterns:
        examples = get_few_shot_examples(pattern, limit=2)
        print(f"\nPattern: {pattern}")
        print(f"  找到 {len(examples)} 个示例")
        if examples:
            print(f"  示例ID: {[ex['id'] for ex in examples]}")
    
    print("\n✅ 按Pattern获取示例测试完成！")


def test_format_prompt():
    """测试格式化Prompt"""
    print("\n" + "=" * 60)
    print("测试格式化Prompt")
    print("=" * 60)
    
    # 获取baseline_characteristics的示例
    prompt = format_few_shot_prompt("baseline_characteristics", limit=1)
    
    print("\n格式化的Prompt:")
    print("-" * 60)
    print(prompt)
    print("-" * 60)
    
    print("\n✅ 格式化Prompt测试完成！")


def test_complete_prompt():
    """测试完整的Prompt生成"""
    print("\n" + "=" * 60)
    print("测试完整的Prompt生成")
    print("=" * 60)
    
    # 模拟一个完整的Prompt
    pattern = "all_vs_control_contrast"
    few_shot_text = format_few_shot_prompt(pattern, limit=2)
    
    complete_prompt = f"""你是Proofic DSL代码生成专家，精通临床统计表格的DSL编写。

任务：根据SAP文档生成标准的Proofic DSL代码。

DSL语法规则：
1. 使用四种主要语法类型：summary, contrast, model, listing
2. 必需元素：use (数据集), pattern (Pattern类型), title (标题), end (结束)
3. 变量使用CDISC标准名称（大写）
4. 变量用 + 连接，分组用 by 关键字

Few-shot示例：

{few_shot_text}

现在请根据以下SAP生成DSL代码：

SAP描述：Table 14.3.2: Treatment Difference at Week 12. This table presents the treatment difference in change from baseline at Week 12 using independent t-test. Reference: Placebo. Dataset: ADEFF. Population: EFFFL.

请生成DSL代码："""
    
    print(complete_prompt)
    
    print("\n✅ 完整Prompt生成测试完成！")


if __name__ == "__main__":
    print("🚀 开始测试Few-shot加载器\n")
    
    # 运行所有测试
    test_load_examples()
    test_get_by_pattern()
    test_format_prompt()
    test_complete_prompt()
    
    print("\n" + "=" * 60)
    print("🎉 所有测试完成！")
    print("=" * 60)
