"""
变量映射规则 - 将SAP中的描述映射到CDISC标准变量
"""

from typing import Dict, List, Optional

# 变量名映射（中英文 -> CDISC标准）
VARIABLE_MAPPING: Dict[str, str] = {
    # 人口统计变量
    "age": "AGE",
    "年龄": "AGE",
    "sex": "SEX",
    "性别": "SEX",
    "gender": "SEX",
    "race": "RACE",
    "种族": "RACE",
    "ethnicity": "ETHNIC",
    "民族": "ETHNIC",
    "region": "REGION",
    "地区": "REGION",
    "country": "COUNTRY",
    "国家": "COUNTRY",
    "site": "SITEID",
    "中心": "SITEID",
    "weight": "WEIGHT",
    "体重": "WEIGHT",
    "height": "HEIGHT",
    "身高": "HEIGHT",
    "bmi": "BMI",
    "体重指数": "BMI",
    
    # 治疗变量
    "treatment": "TRT01A",
    "treatment group": "TRT01A",
    "治疗组": "TRT01A",
    "planned treatment": "TRT01P",
    "actual treatment": "TRT01A",
    "treatment numeric": "TRTPN",
    
    # 人群标志
    "safety": "SAFFL",
    "safety population": "SAFFL",
    "安全性人群": "SAFFL",
    "itt": "ITTFL",
    "intention to treat": "ITTFL",
    "意向治疗": "ITTFL",
    "fas": "FASFL",
    "full analysis set": "FASFL",
    "全分析集": "FASFL",
    "pp": "PPROTFL",
    "per protocol": "PPROTFL",
    "符合方案": "PPROTFL",
    "efficacy": "EFFFL",
    "efficacy population": "EFFFL",
    "疗效人群": "EFFFL",
    
    # 访视变量
    "visit": "AVISIT",
    "访视": "AVISIT",
    "visit number": "AVISITN",
    "访视编号": "AVISITN",
    "week": "AVISIT",
    "周": "AVISIT",
    
    # 疗效变量
    "value": "AVAL",
    "observed value": "AVAL",
    "观测值": "AVAL",
    "change": "CHG",
    "change from baseline": "CHG",
    "较基线变化": "CHG",
    "baseline": "BASE",
    "基线": "BASE",
    "baseline value": "BASE",
    "基线值": "BASE",
    "response": "RESP",
    "应答": "RESP",
    
    # 不良事件变量
    "adverse event": "AEDECOD",
    "不良事件": "AEDECOD",
    "ae": "AEDECOD",
    "preferred term": "AEDECOD",
    "首选术语": "AEDECOD",
    "soc": "AEBODSYS",
    "system organ class": "AEBODSYS",
    "系统器官分类": "AEBODSYS",
    "severity": "AESEV",
    "严重程度": "AESEV",
    "serious": "AESER",
    "严重": "AESER",
    "related": "RELGR1",
    "相关": "RELGR1",
    "treatment emergent": "TRTEMFL",
    "治疗期": "TRTEMFL",
    
    # 受试者变量
    "subject": "USUBJID",
    "subject id": "USUBJID",
    "受试者": "USUBJID",
    "受试者编号": "USUBJID",
    
    # 处置变量
    "disposition": "EOSSTT",
    "处置": "EOSSTT",
    "end of study status": "EOSSTT",
    "研究结束状态": "EOSSTT",
    "discontinuation reason": "DCSREAS",
    "中止原因": "DCSREAS",
}

# 数据集映射
DATASET_MAPPING: Dict[str, str] = {
    "baseline": "ADSL",
    "demographics": "ADSL",
    "人口统计": "ADSL",
    "disposition": "ADSL",
    "处置": "ADSL",
    "subject level": "ADSL",
    "受试者级": "ADSL",
    
    "efficacy": "ADEFF",
    "疗效": "ADEFF",
    "endpoint": "ADEFF",
    "终点": "ADEFF",
    
    "adverse event": "ADAE",
    "adverse events": "ADAE",
    "不良事件": "ADAE",
    "ae": "ADAE",
    "safety": "ADAE",
    "安全性": "ADAE",
    
    "laboratory": "ADLB",
    "lab": "ADLB",
    "实验室": "ADLB",
    
    "vital signs": "ADVS",
    "生命体征": "ADVS",
    
    "time to event": "ADTTE",
    "survival": "ADTTE",
    "生存": "ADTTE",
    
    "tumor": "ADTUMOR",
    "肿瘤": "ADTUMOR",
    "response": "ADTUMOR",
    "应答": "ADTUMOR",
}

# 统计量映射
STATISTICS_MAPPING: Dict[str, str] = {
    "n": "n",
    "count": "n",
    "number": "n",
    "例数": "n",
    
    "mean": "mean",
    "均值": "mean",
    "average": "mean",
    "平均值": "mean",
    
    "sd": "sd",
    "standard deviation": "sd",
    "标准差": "sd",
    
    "median": "median",
    "中位数": "median",
    
    "min": "min",
    "minimum": "min",
    "最小值": "min",
    
    "max": "max",
    "maximum": "max",
    "最大值": "max",
    
    "q1": "q1",
    "quartile 1": "q1",
    "第一四分位数": "q1",
    
    "q3": "q3",
    "quartile 3": "q3",
    "第三四分位数": "q3",
    
    "percent": "pct",
    "percentage": "pct",
    "百分比": "pct",
    "%": "pct",
    
    "ci": "ci95",
    "confidence interval": "ci95",
    "置信区间": "ci95",
    "95% ci": "ci95",
    
    "p value": "p_value",
    "p-value": "p_value",
    "p值": "p_value",
}


def map_variable(term: str) -> Optional[str]:
    """
    映射变量名
    
    Args:
        term: 原始术语（中文或英文）
        
    Returns:
        CDISC标准变量名，如果未找到返回None
    """
    term_lower = term.lower().strip()
    return VARIABLE_MAPPING.get(term_lower)


def map_dataset(term: str) -> Optional[str]:
    """
    映射数据集名
    
    Args:
        term: 原始术语
        
    Returns:
        CDISC标准数据集名，如果未找到返回None
    """
    term_lower = term.lower().strip()
    return DATASET_MAPPING.get(term_lower)


def map_statistic(term: str) -> Optional[str]:
    """
    映射统计量名
    
    Args:
        term: 原始术语
        
    Returns:
        标准统计量名，如果未找到返回None
    """
    term_lower = term.lower().strip()
    return STATISTICS_MAPPING.get(term_lower)


def map_variables_list(terms: List[str]) -> List[str]:
    """
    批量映射变量列表
    
    Args:
        terms: 原始术语列表
        
    Returns:
        映射后的变量列表（未找到的保持原样）
    """
    result = []
    for term in terms:
        mapped = map_variable(term)
        result.append(mapped if mapped else term.upper())
    return result


def infer_dataset_from_variables(variables: List[str]) -> str:
    """
    根据变量推断数据集
    
    Args:
        variables: 变量列表
        
    Returns:
        推断的数据集名
    """
    variables_upper = [v.upper() for v in variables]
    
    # AE相关变量 -> ADAE
    ae_vars = {"AEDECOD", "AEBODSYS", "AESEV", "AESER", "AESTDTC", "AEENDTC"}
    if any(v in ae_vars for v in variables_upper):
        return "ADAE"
    
    # 疗效相关变量 -> ADEFF
    eff_vars = {"AVAL", "CHG", "BASE", "AVISIT"}
    if any(v in eff_vars for v in variables_upper):
        return "ADEFF"
    
    # 人口统计变量 -> ADSL
    demo_vars = {"AGE", "SEX", "RACE", "REGION", "SAFFL", "ITTFL", "EFFFL"}
    if any(v in demo_vars for v in variables_upper):
        return "ADSL"
    
    # 默认返回ADSL
    return "ADSL"


def infer_population_from_context(table_type: str, dataset: str) -> str:
    """
    根据表格类型和数据集推断人群
    
    Args:
        table_type: 表格类型
        dataset: 数据集名
        
    Returns:
        人群标志
    """
    table_type_lower = table_type.lower()
    
    # 安全性表 -> SAFFL
    if "safety" in table_type_lower or "adverse" in table_type_lower or dataset == "ADAE":
        return "SAFFL"
    
    # 疗效表 -> EFFFL
    if "efficacy" in table_type_lower or "endpoint" in table_type_lower or dataset == "ADEFF":
        return "EFFFL"
    
    # 默认返回SAFFL
    return "SAFFL"
