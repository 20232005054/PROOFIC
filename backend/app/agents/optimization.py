"""
优化Agent - DSL代码美化和优化
"""

from typing import Dict, Any, List
from loguru import logger

from .base import BaseAgent


class OptimizationAgent(BaseAgent):
    """优化Agent - 优化DSL代码质量"""
    
    def __init__(self):
        super().__init__("Optimization")
    
    async def execute(self, input_data: Dict[str, Any]) -> Dict[str, Any]:
        """
        优化DSL代码
        
        Input:
            - dsl_code: DSL代码
            - table_spec: 表格规格（可选）
            - semantic_mapping: 语义映射（可选）
            
        Output:
            - optimized_code: 优化后的DSL代码
            - optimizations: 优化项列表
        """
        dsl_code = input_data.get("dsl_code", "")
        table_spec = input_data.get("table_spec", {})
        
        self.log_progress("开始优化DSL代码")
        
        optimizations = []
        optimized_code = dsl_code
        
        # 1. 格式化代码
        optimized_code, format_opts = self._format_code(optimized_code)
        optimizations.extend(format_opts)
        
        # 2. 优化变量命名
        optimized_code, naming_opts = self._optimize_naming(optimized_code, table_spec)
        optimizations.extend(naming_opts)
        
        # 3. 添加注释
        optimized_code, comment_opts = self._add_comments(optimized_code, table_spec)
        optimizations.extend(comment_opts)
        
        # 4. 优化语句顺序
        optimized_code, order_opts = self._optimize_order(optimized_code)
        optimizations.extend(order_opts)
        
        self.log_progress(f"优化完成，应用了{len(optimizations)}项优化")
        
        return {
            "optimized_code": optimized_code,
            "optimizations": optimizations,
            "optimization_count": len(optimizations)
        }
    
    def _format_code(self, code: str) -> tuple[str, List[Dict[str, str]]]:
        """格式化代码"""
        optimizations = []
        lines = code.split('\n')
        formatted_lines = []
        indent_level = 0
        
        for line in lines:
            stripped = line.strip()
            if not stripped:
                continue
            
            # 处理缩进
            if stripped == 'end' or stripped.startswith('}'):
                indent_level = max(0, indent_level - 1)
            
            formatted_lines.append('  ' * indent_level + stripped)
            
            if stripped.endswith('{') or (stripped and not stripped.startswith('end')):
                if any(keyword in stripped for keyword in ['summary', 'contrast', 'model', 'listing']):
                    indent_level += 1
        
        formatted_code = '\n'.join(formatted_lines)
        
        if formatted_code != code:
            optimizations.append({
                "type": "formatting",
                "description": "统一代码缩进和格式"
            })
        
        return formatted_code, optimizations
    
    def _optimize_naming(
        self, 
        code: str, 
        table_spec: Dict[str, Any]
    ) -> tuple[str, List[Dict[str, str]]]:
        """优化变量命名"""
        optimizations = []
        optimized = code
        
        # 检查是否使用了描述性的变量名
        if table_spec:
            title = table_spec.get("title", "")
            if title and "title" not in code.lower():
                optimizations.append({
                    "type": "naming",
                    "description": f"建议添加title: \"{title}\""
                })
        
        return optimized, optimizations
    
    def _add_comments(
        self, 
        code: str, 
        table_spec: Dict[str, Any]
    ) -> tuple[str, List[Dict[str, str]]]:
        """添加注释"""
        optimizations = []
        
        # 检查是否有注释
        if '#' not in code and '//' not in code:
            # 可以添加注释的建议
            if table_spec.get("description"):
                optimizations.append({
                    "type": "comment",
                    "description": "建议添加表格描述注释"
                })
        
        return code, optimizations
    
    def _optimize_order(self, code: str) -> tuple[str, List[Dict[str, str]]]:
        """优化语句顺序"""
        optimizations = []
        lines = code.split('\n')
        
        # 推荐的语句顺序
        preferred_order = [
            'pattern',
            'use',
            'population',
            'visit',
            'where',
            'stats',
            'compare',
            'method',
            'adjust',
            'report',
            'layout',
            'title',
            'footnote'
        ]
        
        # 检查顺序是否合理
        current_order = []
        for line in lines:
            stripped = line.strip()
            for keyword in preferred_order:
                if stripped.startswith(keyword):
                    current_order.append(keyword)
                    break
        
        # 简单检查：pattern应该在前面
        if 'pattern' in current_order and current_order.index('pattern') > 2:
            optimizations.append({
                "type": "order",
                "description": "建议将pattern语句移到前面"
            })
        
        return code, optimizations
