"""
Few-shot示例加载器
"""

import json
from pathlib import Path
from typing import List, Dict, Optional


class FewShotLoader:
    """Few-shot示例加载器"""
    
    def __init__(self, examples_file: str = "knowledge/few_shot_examples.json"):
        self.examples_file = Path(examples_file)
        self.examples: List[Dict] = []
        self._load_examples()
    
    def _load_examples(self):
        """加载示例"""
        try:
            if self.examples_file.exists():
                with open(self.examples_file, 'r', encoding='utf-8') as f:
                    self.examples = json.load(f)
                print(f"加载了 {len(self.examples)} 个Few-shot示例")
            else:
                print(f"Few-shot示例文件不存在: {self.examples_file}")
        except Exception as e:
            print(f"加载Few-shot示例失败: {e}")
    
    def get_examples_by_pattern(self, pattern: str, limit: int = 3) -> List[Dict]:
        """
        根据Pattern获取示例
        
        Args:
            pattern: Pattern键
            limit: 返回示例数量
            
        Returns:
            示例列表
        """
        pattern_examples = [
            ex for ex in self.examples 
            if ex.get("pattern") == pattern
        ]
        
        # 按质量评分排序
        pattern_examples.sort(
            key=lambda x: x.get("quality_score", 0), 
            reverse=True
        )
        
        return pattern_examples[:limit]
    
    def get_all_examples(self, limit: int = 5) -> List[Dict]:
        """
        获取所有示例（按质量评分排序）
        
        Args:
            limit: 返回示例数量
            
        Returns:
            示例列表
        """
        sorted_examples = sorted(
            self.examples,
            key=lambda x: x.get("quality_score", 0),
            reverse=True
        )
        return sorted_examples[:limit]
    
    def format_examples_for_prompt(
        self, 
        examples: List[Dict],
        include_sap: bool = True
    ) -> str:
        """
        格式化示例用于Prompt
        
        Args:
            examples: 示例列表
            include_sap: 是否包含SAP文本
            
        Returns:
            格式化的示例文本
        """
        formatted = []
        
        for i, ex in enumerate(examples, 1):
            formatted.append(f"示例{i}：")
            
            if include_sap and "sap_text" in ex:
                formatted.append(f"SAP描述：{ex['sap_text']}")
                formatted.append("")
            
            formatted.append(f"DSL代码：")
            formatted.append("```tdsl")
            formatted.append(ex.get("dsl_code", ""))
            formatted.append("```")
            formatted.append("")
        
        return "\n".join(formatted)
    
    def get_pattern_list(self) -> List[str]:
        """获取所有Pattern列表"""
        patterns = set(ex.get("pattern") for ex in self.examples)
        return sorted(list(patterns))


# 全局实例
few_shot_loader = FewShotLoader()


def get_few_shot_examples(pattern: Optional[str] = None, limit: int = 3) -> List[Dict]:
    """
    获取Few-shot示例
    
    Args:
        pattern: Pattern键（如果为None，返回通用示例）
        limit: 返回示例数量
        
    Returns:
        示例列表
    """
    if pattern:
        return few_shot_loader.get_examples_by_pattern(pattern, limit)
    else:
        return few_shot_loader.get_all_examples(limit)


def format_few_shot_prompt(pattern: Optional[str] = None, limit: int = 3) -> str:
    """
    格式化Few-shot Prompt
    
    Args:
        pattern: Pattern键
        limit: 示例数量
        
    Returns:
        格式化的Prompt文本
    """
    examples = get_few_shot_examples(pattern, limit)
    return few_shot_loader.format_examples_for_prompt(examples)
