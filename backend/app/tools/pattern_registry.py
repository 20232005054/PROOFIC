"""
Pattern Registry - 读取Proofic的Pattern定义
"""

from typing import Dict, List, Optional, Any
from loguru import logger
import httpx


class PatternRegistry:
    """Pattern注册表 - 从Proofic WASM获取Pattern定义"""
    
    def __init__(self):
        self.patterns: Dict[str, Dict[str, Any]] = {}
        self._load_patterns()
    
    def _load_patterns(self):
        """加载Pattern定义（占位实现）"""
        # TODO: 从Proofic WASM API获取pattern_registry_json()
        # 当前使用硬编码的核心patterns
        
        self.patterns = {
            "baseline_characteristics": {
                "key": "baseline_characteristics",
                "label": "基线特征表",
                "grammar_kind": "summary",
                "clinical_domain": "demography",
                "description": "基线人口学和疾病特征",
                "required_slots": ["variables", "treatment"],
                "optional_slots": ["population", "visit", "total"],
                "default_projection_pattern": "baseline_standard_layout",
                "default_stats": {
                    "continuous": ["mean_sd", "median_q1q3", "min_max"],
                    "categorical": ["count_pct"]
                },
                "default_report_items": ["n", "mean", "sd", "median", "q1", "q3", "min", "max", "count", "pct"],
                "maturity": "stable"
            },
            "visitwise_efficacy_summary": {
                "key": "visitwise_efficacy_summary",
                "label": "访视疗效汇总表",
                "grammar_kind": "summary",
                "clinical_domain": "efficacy",
                "description": "疗效终点按访视描述",
                "required_slots": ["endpoint", "visit", "treatment"],
                "optional_slots": ["population", "total"],
                "default_projection_pattern": "visit_rows_group_columns",
                "default_stats": {
                    "continuous": ["mean_ci", "median_q1q3"]
                },
                "default_report_items": ["n", "mean", "ci95", "median", "q1", "q3"],
                "maturity": "stable"
            },
            "adverse_event_overview": {
                "key": "adverse_event_overview",
                "label": "不良事件总览表",
                "grammar_kind": "summary",
                "clinical_domain": "safety",
                "description": "AE总览",
                "required_slots": ["treatment"],
                "optional_slots": ["population"],
                "default_projection_pattern": "safety_overview_layout",
                "default_stats": {
                    "categorical": ["count_pct"]
                },
                "default_report_items": ["n", "count", "pct"],
                "maturity": "stable"
            },
            "ae_soc_pt_summary": {
                "key": "ae_soc_pt_summary",
                "label": "SOC/PT分层AE表",
                "grammar_kind": "summary",
                "clinical_domain": "safety",
                "description": "SOC/PT分层AE频数",
                "required_slots": ["soc", "pt", "treatment"],
                "optional_slots": ["population"],
                "default_projection_pattern": "nested_category_rows",
                "default_stats": {
                    "categorical": ["count_pct"]
                },
                "default_report_items": ["n", "count", "pct"],
                "maturity": "stable"
            },
            "change_from_baseline_contrast": {
                "key": "change_from_baseline_contrast",
                "label": "基线改变量对比表",
                "grammar_kind": "contrast",
                "clinical_domain": "efficacy",
                "description": "改变量组间比较",
                "required_slots": ["endpoint", "baseline", "treatment"],
                "optional_slots": ["population", "visit", "method"],
                "default_projection_pattern": "descriptive_plus_inference_columns",
                "default_report_items": ["n", "mean", "sd", "difference", "ci95", "p_value"],
                "maturity": "stable"
            },
            "all_vs_control_contrast": {
                "key": "all_vs_control_contrast",
                "label": "多组对照对比表",
                "grammar_kind": "contrast",
                "clinical_domain": "efficacy",
                "description": "多组相对对照",
                "required_slots": ["endpoint", "reference", "treatment"],
                "optional_slots": ["population", "visit", "method"],
                "default_projection_pattern": "contrast_bundle_columns",
                "default_report_items": ["n", "mean", "sd", "difference", "ci95", "p_value"],
                "maturity": "stable"
            },
            "ancova_effect_table": {
                "key": "ancova_effect_table",
                "label": "ANCOVA治疗效应表",
                "grammar_kind": "model",
                "clinical_domain": "efficacy",
                "description": "ANCOVA调整后均值差",
                "required_slots": ["response", "treatment", "covariates"],
                "optional_slots": ["population", "visit"],
                "default_projection_pattern": "model_effect_layout",
                "default_report_items": ["lsmean", "se", "difference", "ci95", "p_value"],
                "maturity": "stable"
            },
            "model_lsmean_table": {
                "key": "model_lsmean_table",
                "label": "模型LSMean表",
                "grammar_kind": "model",
                "clinical_domain": "efficacy",
                "description": "模型调整均值",
                "required_slots": ["response", "model", "treatment"],
                "optional_slots": ["population", "visit", "covariates"],
                "default_projection_pattern": "model_lsmean_layout",
                "default_report_items": ["lsmean", "se", "df", "ci95"],
                "maturity": "stable"
            },
            "adverse_event_listing": {
                "key": "adverse_event_listing",
                "label": "不良事件明细表",
                "grammar_kind": "listing",
                "clinical_domain": "safety",
                "description": "AE明细",
                "required_slots": ["subject_id", "ae_terms", "dates"],
                "optional_slots": ["population", "severity", "relationship"],
                "default_projection_pattern": "subject_event_listing",
                "default_report_items": ["USUBJID", "TRT01A", "AEBODSYS", "AEDECOD", "AESTDTC", "AEENDTC", "AESEV", "AESER"],
                "maturity": "stable"
            },
            # 新增Pattern 10-20
            "analysis_population_counts": {
                "key": "analysis_population_counts",
                "label": "分析人群计数表",
                "grammar_kind": "summary",
                "clinical_domain": "demography",
                "description": "各分析人群的受试者计数",
                "required_slots": ["population_flags", "treatment"],
                "optional_slots": ["total"],
                "default_projection_pattern": "group_plus_total_columns",
                "default_stats": {
                    "categorical": ["count_pct"]
                },
                "default_report_items": ["n", "count", "pct"],
                "maturity": "stable"
            },
            "disposition_summary": {
                "key": "disposition_summary",
                "label": "受试者处置汇总表",
                "grammar_kind": "summary",
                "clinical_domain": "demography",
                "description": "受试者完成/退出情况",
                "required_slots": ["disposition_status", "treatment"],
                "optional_slots": ["population", "reasons"],
                "default_projection_pattern": "sectioned_category_rows",
                "default_stats": {
                    "categorical": ["count_pct"]
                },
                "default_report_items": ["n", "count", "pct"],
                "maturity": "stable"
            },
            "protocol_deviation_summary": {
                "key": "protocol_deviation_summary",
                "label": "方案偏离汇总表",
                "grammar_kind": "summary",
                "clinical_domain": "compliance",
                "description": "方案偏离类型和频数",
                "required_slots": ["deviation_type", "treatment"],
                "optional_slots": ["population", "severity"],
                "default_projection_pattern": "nested_category_rows",
                "default_stats": {
                    "categorical": ["count_pct"]
                },
                "default_report_items": ["n", "count", "pct"],
                "maturity": "stable"
            },
            "exposure_summary": {
                "key": "exposure_summary",
                "label": "暴露量汇总表",
                "grammar_kind": "summary",
                "clinical_domain": "exposure",
                "description": "治疗暴露时长和剂量",
                "required_slots": ["exposure_variables", "treatment"],
                "optional_slots": ["population"],
                "default_projection_pattern": "baseline_standard_layout",
                "default_stats": {
                    "continuous": ["mean_sd", "median_range"]
                },
                "default_report_items": ["n", "mean", "sd", "median", "min", "max"],
                "maturity": "stable"
            },
            "concomitant_medication_summary": {
                "key": "concomitant_medication_summary",
                "label": "合并用药汇总表",
                "grammar_kind": "summary",
                "clinical_domain": "conmed",
                "description": "合并用药按ATC分类汇总",
                "required_slots": ["medication_class", "treatment"],
                "optional_slots": ["population", "medication_name"],
                "default_projection_pattern": "nested_category_rows",
                "default_stats": {
                    "categorical": ["count_pct"]
                },
                "default_report_items": ["n", "count", "pct"],
                "maturity": "stable"
            },
            "laboratory_summary": {
                "key": "laboratory_summary",
                "label": "实验室检查汇总表",
                "grammar_kind": "summary",
                "clinical_domain": "laboratory",
                "description": "实验室参数描述统计",
                "required_slots": ["lab_parameters", "treatment"],
                "optional_slots": ["population", "visit"],
                "default_projection_pattern": "visit_rows_group_columns",
                "default_stats": {
                    "continuous": ["mean_sd", "median_range"]
                },
                "default_report_items": ["n", "mean", "sd", "median", "min", "max"],
                "maturity": "stable"
            },
            "vital_signs_summary": {
                "key": "vital_signs_summary",
                "label": "生命体征汇总表",
                "grammar_kind": "summary",
                "clinical_domain": "vitals",
                "description": "生命体征参数描述统计",
                "required_slots": ["vital_parameters", "treatment"],
                "optional_slots": ["population", "visit"],
                "default_projection_pattern": "visit_rows_group_columns",
                "default_stats": {
                    "continuous": ["mean_sd", "median_range"]
                },
                "default_report_items": ["n", "mean", "sd", "median", "min", "max"],
                "maturity": "stable"
            },
            "laboratory_shift_table": {
                "key": "laboratory_shift_table",
                "label": "实验室检查转移表",
                "grammar_kind": "summary",
                "clinical_domain": "laboratory",
                "description": "基线到访视的异常转移",
                "required_slots": ["lab_parameter", "baseline_category", "visit_category", "treatment"],
                "optional_slots": ["population", "visit"],
                "default_projection_pattern": "shift_table_layout",
                "default_stats": {
                    "categorical": ["count_pct"]
                },
                "default_report_items": ["n", "count", "pct"],
                "maturity": "stable"
            },
            "responder_analysis": {
                "key": "responder_analysis",
                "label": "应答者分析表",
                "grammar_kind": "contrast",
                "clinical_domain": "efficacy",
                "description": "二分类应答率组间比较",
                "required_slots": ["responder_definition", "treatment"],
                "optional_slots": ["population", "visit", "method"],
                "default_projection_pattern": "binary_outcome_contrast",
                "default_report_items": ["n", "responders", "pct", "difference", "ci95", "p_value"],
                "maturity": "stable"
            },
            "time_to_event_analysis": {
                "key": "time_to_event_analysis",
                "label": "生存分析表",
                "grammar_kind": "model",
                "clinical_domain": "efficacy",
                "description": "Kaplan-Meier和Cox回归",
                "required_slots": ["event", "time", "treatment"],
                "optional_slots": ["population", "covariates"],
                "default_projection_pattern": "survival_analysis_layout",
                "default_report_items": ["n", "events", "median_survival", "hr", "ci95", "p_value"],
                "maturity": "stable"
            },
            "mixed_model_repeated_measures": {
                "key": "mixed_model_repeated_measures",
                "label": "MMRM分析表",
                "grammar_kind": "model",
                "clinical_domain": "efficacy",
                "description": "混合效应重复测量模型",
                "required_slots": ["response", "visit", "treatment"],
                "optional_slots": ["population", "covariates", "baseline"],
                "default_projection_pattern": "mmrm_layout",
                "default_report_items": ["lsmean", "se", "difference", "ci95", "p_value"],
                "maturity": "stable"
            },
            "subgroup_analysis": {
                "key": "subgroup_analysis",
                "label": "亚组分析表",
                "grammar_kind": "contrast",
                "clinical_domain": "efficacy",
                "description": "按亚组分层的治疗效应",
                "required_slots": ["endpoint", "subgroup_variable", "treatment"],
                "optional_slots": ["population", "visit", "interaction_test"],
                "default_projection_pattern": "subgroup_forest_layout",
                "default_report_items": ["subgroup", "n", "difference", "ci95", "p_value", "interaction_p"],
                "maturity": "stable"
            },
            "subject_listing": {
                "key": "subject_listing",
                "label": "受试者清单",
                "grammar_kind": "listing",
                "clinical_domain": "demography",
                "description": "受试者基本信息清单",
                "required_slots": ["subject_id", "demographics"],
                "optional_slots": ["treatment", "site", "population"],
                "default_projection_pattern": "subject_listing",
                "default_report_items": ["USUBJID", "TRT01A", "AGE", "SEX", "RACE", "SITEID"],
                "maturity": "stable"
            },
            "laboratory_listing": {
                "key": "laboratory_listing",
                "label": "实验室检查清单",
                "grammar_kind": "listing",
                "clinical_domain": "laboratory",
                "description": "实验室检查明细数据",
                "required_slots": ["subject_id", "lab_test", "values", "dates"],
                "optional_slots": ["population", "abnormal_flag"],
                "default_projection_pattern": "lab_listing",
                "default_report_items": ["USUBJID", "LBTESTCD", "LBTEST", "LBSTRESN", "LBSTRESU", "LBDTC", "LBNRIND"],
                "maturity": "stable"
            },
            "pk_parameter_summary": {
                "key": "pk_parameter_summary",
                "label": "药代动力学参数汇总表",
                "grammar_kind": "summary",
                "clinical_domain": "pharmacokinetics",
                "description": "PK参数描述统计",
                "required_slots": ["pk_parameters", "treatment"],
                "optional_slots": ["population", "dose", "period"],
                "default_projection_pattern": "pk_parameter_layout",
                "default_stats": {
                    "continuous": ["geometric_mean", "cv_pct", "median_range"]
                },
                "default_report_items": ["n", "geometric_mean", "cv_pct", "median", "min", "max"],
                "maturity": "stable"
            },
        }
        
        logger.info(f"加载了 {len(self.patterns)} 个Pattern定义")
    
    def get_pattern(self, key: str) -> Optional[Dict[str, Any]]:
        """获取指定Pattern"""
        return self.patterns.get(key)
    
    def get_patterns_by_kind(self, grammar_kind: str) -> List[Dict[str, Any]]:
        """获取指定grammar kind的所有patterns"""
        return [
            p for p in self.patterns.values()
            if p["grammar_kind"] == grammar_kind
        ]
    
    def get_patterns_by_domain(self, clinical_domain: str) -> List[Dict[str, Any]]:
        """获取指定临床领域的所有patterns"""
        return [
            p for p in self.patterns.values()
            if p["clinical_domain"] == clinical_domain
        ]
    
    def search_patterns(self, query: str) -> List[Dict[str, Any]]:
        """搜索Pattern（模糊匹配）"""
        query_lower = query.lower()
        results = []
        
        for pattern in self.patterns.values():
            if (query_lower in pattern["key"].lower() or
                query_lower in pattern["label"].lower() or
                query_lower in pattern["description"].lower()):
                results.append(pattern)
        
        return results
    
    def get_all_patterns(self) -> List[Dict[str, Any]]:
        """获取所有Pattern"""
        return list(self.patterns.values())
    
    def match_pattern(
        self,
        table_type: str,
        variables: List[str],
        clinical_context: Optional[str] = None
    ) -> List[Dict[str, Any]]:
        """
        根据表格类型和变量匹配最佳Pattern
        
        Args:
            table_type: 表格类型（demographics/efficacy/safety等）
            variables: 变量列表
            clinical_context: 临床上下文（可选）
            
        Returns:
            匹配的Pattern列表（按相关性排序）
        """
        candidates = []
        
        # 1. 按临床领域筛选
        domain_patterns = self.get_patterns_by_domain(table_type)
        if not domain_patterns:
            # 如果没有精确匹配，返回所有patterns
            domain_patterns = self.get_all_patterns()
        
        # 2. 计算相关性得分
        for pattern in domain_patterns:
            score = self._calculate_relevance_score(
                pattern, variables, clinical_context
            )
            if score > 0:
                candidates.append({
                    "pattern": pattern,
                    "score": score,
                    "confidence": min(score / 10.0, 1.0)  # 归一化到0-1
                })
        
        # 3. 按得分排序
        candidates.sort(key=lambda x: x["score"], reverse=True)
        
        return candidates
    
    def _calculate_relevance_score(
        self,
        pattern: Dict[str, Any],
        variables: List[str],
        clinical_context: Optional[str]
    ) -> float:
        """计算Pattern相关性得分"""
        score = 0.0
        
        # 基础得分：pattern成熟度
        if pattern["maturity"] == "stable":
            score += 2.0
        elif pattern["maturity"] == "draft":
            score += 1.0
        
        # 变量匹配得分
        required_slots = pattern.get("required_slots", [])
        variables_lower = [v.lower() for v in variables]
        
        for slot in required_slots:
            slot_lower = slot.lower()
            # 检查是否有变量名包含槽位关键词
            if any(slot_lower in var for var in variables_lower):
                score += 3.0
        
        # 临床上下文匹配
        if clinical_context:
            context_lower = clinical_context.lower()
            if context_lower in pattern["description"].lower():
                score += 2.0
            if context_lower in pattern["label"].lower():
                score += 1.0
        
        return score


# 全局Pattern注册表实例
pattern_registry = PatternRegistry()

# 导出PATTERNS字典供其他模块使用
PATTERNS = pattern_registry.patterns
