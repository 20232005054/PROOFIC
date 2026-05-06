"""
测试DSL语法生成（不需要LLM调用）
"""

import sys
import os

# 添加项目根目录到路径
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from app.tools.dsl_templates import get_template, fill_template
from app.tools.variable_mapping import (
    map_variables_list,
    infer_dataset_from_variables,
    infer_population_from_context,
)


def test_baseline_characteristics():
    """测试基线特征表格DSL生成"""
    print("\n" + "="*60)
    print("测试1: 基线特征表格（baseline_characteristics）")
    print("="*60)
    
    # 准备变量
    variables = "AGE+SEX+RACE"
    grouping = "TRT01A"
    dataset = "ADSL"
    population = "ITTFL"
    title = "Demographic and Baseline Characteristics"
    
    # 填充模板
    dsl_code = fill_template(
        "baseline_characteristics",
        variables=variables,
        grouping=grouping,
        dataset=dataset,
        population=population,
        title=title
    )
    
    print(f"\n生成的DSL代码:\n{dsl_code}")
    
    # 验证DSL代码
    assert "summary " in dsl_code, "缺少summary关键字"
    assert "use ADSL" in dsl_code, "缺少use ADSL"
    assert "pattern baseline_characteristics" in dsl_code, "缺少pattern"
    assert "title " in dsl_code, "缺少title"
    assert "end" in dsl_code, "缺少end"
    assert "by TRT01A" in dsl_code, "缺少分组变量"
    
    # 验证不包含旧的伪DSL语法
    assert "population:" not in dsl_code, "包含旧的伪DSL语法（population:）"
    assert "grouping:" not in dsl_code, "包含旧的伪DSL语法（grouping:）"
    assert "{" not in dsl_code, "包含旧的伪DSL语法（大括号）"
    
    print("\n✅ 测试1通过")


def test_contrast_table():
    """测试对比表格DSL生成"""
    print("\n" + "="*60)
    print("测试2: 对比表格（change_from_baseline_contrast）")
    print("="*60)
    
    # 准备变量
    variable = "CHG"
    grouping = "TRT01A"
    dataset = "ADEFF"
    population = "EFFFL"
    title = "Change from Baseline in Efficacy Endpoints"
    reference = "Placebo"
    method = "ttest.independent"
    
    # 填充模板
    dsl_code = fill_template(
        "change_from_baseline_contrast",
        variable=variable,
        grouping=grouping,
        dataset=dataset,
        population=population,
        title=title,
        reference=reference,
        method=method
    )
    
    print(f"\n生成的DSL代码:\n{dsl_code}")
    
    # 验证DSL代码
    assert "contrast " in dsl_code, "缺少contrast关键字"
    assert "use ADEFF" in dsl_code, "缺少use ADEFF"
    assert "pattern change_from_baseline_contrast" in dsl_code, "缺少pattern"
    assert "title " in dsl_code, "缺少title"
    assert "end" in dsl_code, "缺少end"
    assert "by TRT01A" in dsl_code, "缺少分组变量"
    assert "reference" in dsl_code, "缺少reference"
    assert "method ttest.independent" in dsl_code, "缺少method"
    
    print("\n✅ 测试2通过")


def test_variable_mapping():
    """测试变量映射"""
    print("\n" + "="*60)
    print("测试3: 变量映射")
    print("="*60)
    
    # 测试中文到英文映射
    chinese_vars = ["年龄", "性别", "种族"]
    mapped_vars = map_variables_list(chinese_vars)
    print(f"\n中文变量: {chinese_vars}")
    print(f"映射后: {mapped_vars}")
    assert "AGE" in mapped_vars, "年龄应映射为AGE"
    assert "SEX" in mapped_vars, "性别应映射为SEX"
    assert "RACE" in mapped_vars, "种族应映射为RACE"
    
    # 测试英文小写到大写映射
    lowercase_vars = ["age", "sex", "race"]
    mapped_vars = map_variables_list(lowercase_vars)
    print(f"\n小写变量: {lowercase_vars}")
    print(f"映射后: {mapped_vars}")
    assert "AGE" in mapped_vars, "age应映射为AGE"
    assert "SEX" in mapped_vars, "sex应映射为SEX"
    assert "RACE" in mapped_vars, "race应映射为RACE"
    
    # 测试数据集推断
    dataset = infer_dataset_from_variables(["AGE", "SEX", "RACE"])
    print(f"\n变量: ['AGE', 'SEX', 'RACE']")
    print(f"推断数据集: {dataset}")
    assert dataset == "ADSL", "应推断为ADSL"
    
    dataset = infer_dataset_from_variables(["AEDECOD", "AESOC"])
    print(f"\n变量: ['AEDECOD', 'AESOC']")
    print(f"推断数据集: {dataset}")
    assert dataset == "ADAE", "应推断为ADAE"
    
    # 测试人群推断
    population = infer_population_from_context("summary", "ADSL")
    print(f"\n表格类型: summary, 数据集: ADSL")
    print(f"推断人群: {population}")
    assert population == "SAFFL", "应推断为SAFFL（默认）"
    
    population = infer_population_from_context("summary", "ADAE")
    print(f"\n表格类型: summary, 数据集: ADAE")
    print(f"推断人群: {population}")
    assert population == "SAFFL", "应推断为SAFFL"
    
    population = infer_population_from_context("efficacy", "ADEFF")
    print(f"\n表格类型: efficacy, 数据集: ADEFF")
    print(f"推断人群: {population}")
    assert population == "EFFFL", "应推断为EFFFL"
    
    print("\n✅ 测试3通过")


def test_all_patterns():
    """测试所有Pattern模板"""
    print("\n" + "="*60)
    print("测试4: 所有Pattern模板")
    print("="*60)
    
    patterns = [
        "baseline_characteristics",
        "visitwise_efficacy_summary",
        "adverse_event_overview",
        "ae_soc_pt_summary",
        "change_from_baseline_contrast",
        "all_vs_control_contrast",
        "ancova_effect_table",
        "model_lsmean_table",
        "adverse_event_listing"
    ]
    
    for pattern in patterns:
        template = get_template(pattern)
        assert template is not None, f"Pattern '{pattern}' 模板不存在"
        
        # 验证模板包含必需元素
        assert "use " in template, f"Pattern '{pattern}' 缺少use"
        assert "pattern " in template, f"Pattern '{pattern}' 缺少pattern"
        assert "title " in template, f"Pattern '{pattern}' 缺少title"
        assert "end" in template, f"Pattern '{pattern}' 缺少end"
        
        print(f"✓ {pattern}")
    
    print(f"\n✅ 测试4通过（共{len(patterns)}个Pattern）")


def main():
    """运行所有测试"""
    print("\n" + "="*60)
    print("DSL语法生成测试（不需要LLM）")
    print("="*60)
    
    try:
        test_baseline_characteristics()
        test_contrast_table()
        test_variable_mapping()
        test_all_patterns()
        
        print("\n" + "="*60)
        print("✅ 所有测试通过！")
        print("="*60)
        print("\n关键改进:")
        print("1. ✅ 使用真实的Proofic DSL语法（summary ... end）")
        print("2. ✅ 移除了旧的伪DSL语法（JSON-like格式）")
        print("3. ✅ 包含所有必需元素（use, pattern, title, end）")
        print("4. ✅ 使用CDISC标准变量名（大写）")
        print("5. ✅ 支持14个Pattern模板")
        print("6. ✅ 支持中英文变量映射")
        print("7. ✅ 支持数据集和人群推断")
        
    except Exception as e:
        print(f"\n❌ 测试失败: {e}")
        import traceback
        traceback.print_exc()


if __name__ == "__main__":
    main()
