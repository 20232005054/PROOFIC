"""
测试DSL工具：模板和映射功能
"""

from app.tools.dsl_templates import get_template, fill_template
from app.tools.variable_mapping import (
    map_variable,
    map_dataset,
    map_statistic,
    map_variables_list,
    infer_dataset_from_variables,
    infer_population_from_context,
)


def test_templates():
    """测试DSL模板"""
    print("=" * 60)
    print("测试DSL模板")
    print("=" * 60)
    
    # 测试1: 基线特征表
    print("\n1. 基线特征表模板:")
    template = get_template("baseline_characteristics")
    print(f"模板长度: {len(template)} 字符")
    print(f"模板预览:\n{template[:200]}...")
    
    # 填充模板
    filled = fill_template(
        "baseline_characteristics",
        variables="AGE+SEX+RACE",
        grouping="TRT01A",
        dataset="ADSL",
        population="SAFFL",
        title="Baseline Demographics"
    )
    print(f"\n填充后的DSL:\n{filled}")
    
    # 测试2: 治疗组对比
    print("\n" + "=" * 60)
    print("2. 治疗组对比模板:")
    filled = fill_template(
        "all_vs_control_contrast",
        variable="CHG",
        grouping="TRT01A",
        dataset="ADEFF",
        population="EFFFL",
        title="Change from Baseline at Week 12",
        reference="Placebo",
        method="ttest.independent"
    )
    print(f"填充后的DSL:\n{filled}")
    
    # 测试3: ANCOVA
    print("\n" + "=" * 60)
    print("3. ANCOVA模板:")
    filled = fill_template(
        "ancova_effect_table",
        grouping="TRT01A",
        dataset="ADEFF",
        population="EFFFL",
        title="ANCOVA Treatment Effect"
    )
    print(f"填充后的DSL:\n{filled}")
    
    print("\n✅ 模板测试完成！")


def test_variable_mapping():
    """测试变量映射"""
    print("\n" + "=" * 60)
    print("测试变量映射")
    print("=" * 60)
    
    # 测试1: 单个变量映射
    print("\n1. 单个变量映射:")
    test_vars = ["age", "年龄", "sex", "性别", "treatment", "治疗组", "safety", "visit"]
    for var in test_vars:
        mapped = map_variable(var)
        print(f"  {var:15} -> {mapped}")
    
    # 测试2: 批量变量映射
    print("\n2. 批量变量映射:")
    input_vars = ["age", "sex", "race", "weight", "height", "bmi"]
    mapped_vars = map_variables_list(input_vars)
    print(f"  输入: {input_vars}")
    print(f"  输出: {mapped_vars}")
    
    # 测试3: 数据集映射
    print("\n3. 数据集映射:")
    test_datasets = ["demographics", "人口统计", "efficacy", "疗效", "adverse event", "不良事件"]
    for ds in test_datasets:
        mapped = map_dataset(ds)
        print(f"  {ds:20} -> {mapped}")
    
    # 测试4: 统计量映射
    print("\n4. 统计量映射:")
    test_stats = ["mean", "均值", "sd", "标准差", "median", "中位数", "percent", "百分比"]
    for stat in test_stats:
        mapped = map_statistic(stat)
        print(f"  {stat:15} -> {mapped}")
    
    print("\n✅ 变量映射测试完成！")


def test_inference():
    """测试智能推断"""
    print("\n" + "=" * 60)
    print("测试智能推断")
    print("=" * 60)
    
    # 测试1: 根据变量推断数据集
    print("\n1. 根据变量推断数据集:")
    test_cases = [
        (["AGE", "SEX", "RACE"], "人口统计变量"),
        (["AVAL", "CHG", "BASE"], "疗效变量"),
        (["AEDECOD", "AEBODSYS", "AESEV"], "不良事件变量"),
        (["SAFFL", "ITTFL", "EFFFL"], "人群标志"),
    ]
    for vars, desc in test_cases:
        dataset = infer_dataset_from_variables(vars)
        print(f"  {desc:20} {vars} -> {dataset}")
    
    # 测试2: 根据上下文推断人群
    print("\n2. 根据上下文推断人群:")
    test_cases = [
        ("safety table", "ADAE", "安全性表"),
        ("efficacy analysis", "ADEFF", "疗效分析"),
        ("adverse event summary", "ADAE", "不良事件汇总"),
        ("baseline characteristics", "ADSL", "基线特征"),
    ]
    for table_type, dataset, desc in test_cases:
        population = infer_population_from_context(table_type, dataset)
        print(f"  {desc:20} ({dataset}) -> {population}")
    
    print("\n✅ 智能推断测试完成！")


def test_complete_workflow():
    """测试完整工作流"""
    print("\n" + "=" * 60)
    print("测试完整工作流：从SAP描述到DSL代码")
    print("=" * 60)
    
    # 模拟SAP描述
    sap_description = {
        "title": "Baseline Demographics and Clinical Characteristics",
        "table_type": "baseline characteristics",
        "variables": ["age", "sex", "race", "weight", "height", "bmi"],
        "grouping": "treatment",
        "statistics": ["n", "mean", "sd", "median", "min", "max", "percent"]
    }
    
    print("\n输入SAP描述:")
    print(f"  标题: {sap_description['title']}")
    print(f"  类型: {sap_description['table_type']}")
    print(f"  变量: {sap_description['variables']}")
    print(f"  分组: {sap_description['grouping']}")
    
    # Step 1: 映射变量
    mapped_vars = map_variables_list(sap_description['variables'])
    print(f"\n映射后的变量: {mapped_vars}")
    
    # Step 2: 推断数据集
    dataset = infer_dataset_from_variables(mapped_vars)
    print(f"推断的数据集: {dataset}")
    
    # Step 3: 推断人群
    population = infer_population_from_context(sap_description['table_type'], dataset)
    print(f"推断的人群: {population}")
    
    # Step 4: 映射分组变量
    grouping = map_variable(sap_description['grouping']) or "TRT01A"
    print(f"分组变量: {grouping}")
    
    # Step 5: 填充模板
    dsl_code = fill_template(
        "baseline_characteristics",
        variables="+".join(mapped_vars),
        grouping=grouping,
        dataset=dataset,
        population=population,
        title=sap_description['title']
    )
    
    print(f"\n生成的DSL代码:")
    print("=" * 60)
    print(dsl_code)
    print("=" * 60)
    
    print("\n✅ 完整工作流测试完成！")


if __name__ == "__main__":
    print("🚀 开始测试DSL工具\n")
    
    # 运行所有测试
    test_templates()
    test_variable_mapping()
    test_inference()
    test_complete_workflow()
    
    print("\n" + "=" * 60)
    print("🎉 所有测试完成！")
    print("=" * 60)
