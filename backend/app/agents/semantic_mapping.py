"""
语义映射Agent - 将表格规格映射到DSL Pattern
"""

from typing import Dict, Any
from loguru import logger

from .base import BaseAgent
from app.models.schemas import SemanticMapping, PatternType
from app.tools.pattern_registry import PatternRegistry


class SemanticMappingAgent(BaseAgent):
    """语义映射Agent"""
    
    def __init__(self):
        super().__init__("SemanticMapping")
        self.pattern_registry = PatternRegistry()
    
    async def execute(self, input_data: Dict[str, Any]) -> Dict[str, Any]:
        """
        将表格规格映射到Pattern
        
        Input:
            - table_spec: 表格规格
            
        Output:
            - semantic_mapping: 语义映射结果
        """
        table_spec = input_data.get("table_spec", {})
        self.log_progress(f"开始语义映射，表格类型: {table_spec.get('table_type')}")
        
        # 1. 从Pattern Registry匹配最佳pattern
        table_type = table_spec.get("table_type", "summary")
        variables = table_spec.get("rows", []) + table_spec.get("columns", [])
        description = table_spec.get("description", "")
        
        # 2. 使用Pattern Registry进行匹配
        candidates = self.pattern_registry.match_pattern(
            table_type=table_type,
            variables=variables,
            clinical_context=description
        )
        
        # 3. 选择最佳匹配
        if candidates:
            best_match = candidates[0]
            pattern_def = best_match["pattern"]
            confidence = best_match["confidence"]
            
            self.log_progress(
                f"匹配到Pattern: {pattern_def['key']} "
                f"(置信度: {confidence:.2f})"
            )
            
            # 4. 构建语义映射
            semantic_mapping = SemanticMapping(
                pattern=self._map_to_pattern_type(pattern_def["grammar_kind"]),
                pattern_key=pattern_def["key"],
                confidence=confidence,
                domain_slots=self._extract_domain_slots(table_spec, pattern_def),
                projection_preset=pattern_def.get("default_projection_pattern", "standard"),
                reasoning=f"表格类型为{table_type}，匹配{pattern_def['label']}"
            )
        else:
            # 没有匹配到，使用默认
            self.log_progress("未找到匹配的Pattern，使用默认summary")
            semantic_mapping = SemanticMapping(
                pattern=PatternType.SUMMARY,
                pattern_key="baseline_characteristics",
                confidence=0.5,
                domain_slots=self._extract_default_slots(table_spec),
                projection_preset="standard",
                reasoning="未找到精确匹配，使用默认pattern"
            )
        
        self.log_progress(f"语义映射完成，Pattern: {semantic_mapping.pattern}")
        
        return {
            "semantic_mapping": semantic_mapping.model_dump(),
            "candidates": [
                {
                    "pattern_key": c["pattern"]["key"],
                    "label": c["pattern"]["label"],
                    "confidence": c["confidence"]
                }
                for c in candidates[:3]  # 返回前3个候选
            ]
        }
    
    def _map_to_pattern_type(self, grammar_kind: str) -> PatternType:
        """将grammar_kind映射到PatternType枚举"""
        mapping = {
            "summary": PatternType.SUMMARY,
            "contrast": PatternType.CONTRAST,
            "model": PatternType.MODEL,
            "listing": PatternType.LISTING
        }
        return mapping.get(grammar_kind, PatternType.SUMMARY)
    
    def _extract_domain_slots(
        self,
        table_spec: Dict[str, Any],
        pattern_def: Dict[str, Any]
    ) -> Dict[str, str]:
        """从表格规格中提取领域槽位"""
        slots = {}
        
        # 基本槽位
        rows = table_spec.get("rows", [])
        columns = table_spec.get("columns", [])
        
        # 根据pattern类型提取不同的槽位
        grammar_kind = pattern_def["grammar_kind"]
        
        if grammar_kind == "summary":
            # summary类型：variables + grouping
            slots["variables"] = ", ".join(rows[:5])  # 最多5个变量
            if columns:
                slots["grouping"] = columns[0]  # 第一个列变量作为分组
            slots["population"] = "ITT"  # 默认人群
            
        elif grammar_kind == "contrast":
            # contrast类型：endpoint + treatment + reference
            if rows:
                slots["endpoint"] = rows[0]  # 第一个行变量作为终点
            if columns:
                slots["treatment"] = columns[0]
                if len(columns) > 1:
                    slots["reference"] = columns[1]
            
        elif grammar_kind == "model":
            # model类型：response + treatment + covariates
            if rows:
                slots["response"] = rows[0]
            if columns:
                slots["treatment"] = columns[0]
            if len(rows) > 1:
                slots["covariates"] = ", ".join(rows[1:3])
        
        elif grammar_kind == "listing":
            # listing类型：columns
            slots["columns"] = ", ".join(rows + columns)
        
        return slots
    
    def _extract_default_slots(self, table_spec: Dict[str, Any]) -> Dict[str, str]:
        """提取默认槽位"""
        rows = table_spec.get("rows", [])
        columns = table_spec.get("columns", [])
        
        return {
            "population": "ITT",
            "grouping": columns[0] if columns else "treatment",
            "variables": ", ".join(rows[:3]) if rows else "age, gender, race"
        }

