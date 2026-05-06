"""
审核Agent - 质量检查和合规性验证
"""

from typing import Dict, Any, List
from loguru import logger

from .base import BaseAgent


class ReviewAgent(BaseAgent):
    """审核Agent - 检查DSL代码质量和合规性"""
    
    def __init__(self):
        super().__init__("Review")
    
    async def execute(self, input_data: Dict[str, Any]) -> Dict[str, Any]:
        """
        审核DSL代码
        
        Input:
            - dsl_code: DSL代码
            - validation_result: 验证结果
            - table_spec: 表格规格（可选）
            - semantic_mapping: 语义映射（可选）
            
        Output:
            - review_result: 审核结果
            - issues: 问题列表
            - suggestions: 建议列表
            - quality_score: 质量评分（0-100）
        """
        dsl_code = input_data.get("dsl_code", "")
        validation_result = input_data.get("validation_result", {})
        table_spec = input_data.get("table_spec", {})
        semantic_mapping = input_data.get("semantic_mapping", {})
        
        self.log_progress("开始审核DSL代码")
        
        issues = []
        suggestions = []
        
        # 1. 检查语法有效性
        syntax_issues = self._check_syntax(validation_result)
        issues.extend(syntax_issues)
        
        # 2. 检查必需元素
        required_issues = self._check_required_elements(dsl_code, semantic_mapping)
        issues.extend(required_issues)
        
        # 3. 检查最佳实践
        practice_suggestions = self._check_best_practices(dsl_code)
        suggestions.extend(practice_suggestions)
        
        # 4. 检查完整性
        completeness_suggestions = self._check_completeness(dsl_code, table_spec)
        suggestions.extend(completeness_suggestions)
        
        # 5. 检查一致性
        consistency_issues = self._check_consistency(dsl_code, table_spec, semantic_mapping)
        issues.extend(consistency_issues)
        
        # 6. 计算质量评分
        quality_score = self._calculate_quality_score(issues, suggestions, validation_result)
        
        # 7. 生成审核结果
        review_result = self._generate_review_result(
            quality_score, issues, suggestions
        )
        
        self.log_progress(
            f"审核完成，质量评分: {quality_score}/100, "
            f"发现{len(issues)}个问题，{len(suggestions)}条建议"
        )
        
        return {
            "review_result": review_result,
            "issues": issues,
            "suggestions": suggestions,
            "quality_score": quality_score
        }
    
    def _check_syntax(self, validation_result: Dict[str, Any]) -> List[Dict[str, str]]:
        """检查语法有效性"""
        issues = []
        
        if not validation_result.get("valid", True):
            diagnostics = validation_result.get("diagnostics", [])
            for diag in diagnostics:
                issues.append({
                    "severity": "error",
                    "category": "syntax",
                    "message": diag.get("message", "语法错误"),
                    "line": diag.get("line")
                })
        
        return issues
    
    def _check_required_elements(
        self, 
        code: str, 
        semantic_mapping: Dict[str, Any]
    ) -> List[Dict[str, str]]:
        """检查必需元素"""
        issues = []
        
        # 检查pattern
        if 'pattern' not in code:
            issues.append({
                "severity": "warning",
                "category": "required",
                "message": "缺少pattern声明，建议添加"
            })
        
        # 检查population
        if 'population' not in code:
            issues.append({
                "severity": "info",
                "category": "required",
                "message": "缺少population声明，建议明确分析人群"
            })
        
        # 检查title
        if 'title' not in code:
            issues.append({
                "severity": "info",
                "category": "required",
                "message": "缺少title，建议添加表格标题"
            })
        
        return issues
    
    def _check_best_practices(self, code: str) -> List[Dict[str, str]]:
        """检查最佳实践"""
        suggestions = []
        
        # 检查是否使用了layout
        if 'layout' not in code:
            suggestions.append({
                "category": "best_practice",
                "message": "建议添加layout指定投影模式"
            })
        
        # 检查是否指定了统计量
        if 'stats' not in code and 'summary' in code:
            suggestions.append({
                "category": "best_practice",
                "message": "summary表建议明确指定stats统计量"
            })
        
        # 检查是否有method
        if 'contrast' in code and 'method' not in code:
            suggestions.append({
                "category": "best_practice",
                "message": "contrast表建议指定method统计方法"
            })
        
        return suggestions
    
    def _check_completeness(
        self, 
        code: str, 
        table_spec: Dict[str, Any]
    ) -> List[Dict[str, str]]:
        """检查完整性"""
        suggestions = []
        
        # 检查变量是否完整
        if table_spec:
            spec_vars = set(table_spec.get("rows", []))
            # 简单检查：是否包含主要变量
            if spec_vars:
                code_lower = code.lower()
                missing_vars = [v for v in spec_vars if v.lower() not in code_lower]
                if missing_vars and len(missing_vars) < len(spec_vars):
                    suggestions.append({
                        "category": "completeness",
                        "message": f"可能缺少变量: {', '.join(missing_vars[:3])}"
                    })
        
        return suggestions
    
    def _check_consistency(
        self,
        code: str,
        table_spec: Dict[str, Any],
        semantic_mapping: Dict[str, Any]
    ) -> List[Dict[str, str]]:
        """检查一致性"""
        issues = []
        
        # 检查pattern与grammar kind的一致性
        if semantic_mapping:
            pattern_key = semantic_mapping.get("pattern_key", "")
            if pattern_key:
                # 检查代码中的主语句是否与pattern匹配
                if 'summary' in pattern_key and 'summary' not in code:
                    issues.append({
                        "severity": "warning",
                        "category": "consistency",
                        "message": f"Pattern '{pattern_key}' 应使用summary语句"
                    })
                elif 'contrast' in pattern_key and 'contrast' not in code:
                    issues.append({
                        "severity": "warning",
                        "category": "consistency",
                        "message": f"Pattern '{pattern_key}' 应使用contrast语句"
                    })
        
        return issues
    
    def _calculate_quality_score(
        self,
        issues: List[Dict[str, str]],
        suggestions: List[Dict[str, str]],
        validation_result: Dict[str, Any]
    ) -> int:
        """计算质量评分"""
        score = 100
        
        # 语法错误严重扣分
        if not validation_result.get("valid", True):
            score -= 30
        
        # 按问题严重程度扣分
        for issue in issues:
            severity = issue.get("severity", "info")
            if severity == "error":
                score -= 15
            elif severity == "warning":
                score -= 10
            elif severity == "info":
                score -= 5
        
        # 建议扣少量分
        score -= len(suggestions) * 2
        
        return max(0, min(100, score))
    
    def _generate_review_result(
        self,
        quality_score: int,
        issues: List[Dict[str, str]],
        suggestions: List[Dict[str, str]]
    ) -> str:
        """生成审核结果摘要"""
        if quality_score >= 90:
            result = "优秀"
        elif quality_score >= 75:
            result = "良好"
        elif quality_score >= 60:
            result = "合格"
        else:
            result = "需要改进"
        
        summary = f"质量评分: {quality_score}/100 ({result})\n"
        
        if issues:
            summary += f"发现 {len(issues)} 个问题\n"
        
        if suggestions:
            summary += f"有 {len(suggestions)} 条优化建议"
        
        return summary
