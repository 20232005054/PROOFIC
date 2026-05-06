"""
DSL生成Agent - 生成并验证DSL代码
"""

import os
import json
from typing import Dict, Any, List
from loguru import logger
from dashscope import Generation

from .base import BaseAgent
from app.tools.proofic_client import ProoficClient
from app.config.settings import settings


class DSLGenerationAgent(BaseAgent):
    """DSL生成Agent - 使用LLM生成DSL并通过Proofic验证"""
    
    def __init__(self):
        super().__init__("DSLGeneration")
        self.proofic = ProoficClient()
        self.max_retries = settings.MAX_RETRIES
        self.model = "qwen-max"
        self.temperature = 0.1
    
    async def execute(self, input_data: Dict[str, Any]) -> Dict[str, Any]:
        """
        生成并验证DSL代码
        
        Input:
            - table_spec: 表格规格
            - semantic_mapping: 语义映射（可选）
            
        Output:
            - dsl_code: 生成的DSL代码
            - validation_result: 验证结果
        """
        table_spec = input_data.get("table_spec", {})
        semantic_mapping = input_data.get("semantic_mapping", {})
        
        self.log_progress("开始生成DSL代码")
        
        # 1. 使用LLM生成初始DSL
        dsl_code = await self._generate_with_llm(table_spec, semantic_mapping)
        
        # 2. 使用Proofic验证并修复
        dsl_code, validation_result = await self._validate_and_fix(dsl_code)
        
        self.log_progress("DSL代码生成完成")
        
        return {
            "dsl_code": dsl_code,
            "validation_result": validation_result
        }
    
    async def _generate_with_llm(
        self, 
        table_spec: Dict[str, Any],
        semantic_mapping: Dict[str, Any]
    ) -> str:
        """使用LLM生成DSL代码"""
        
        prompt = self._build_generation_prompt(table_spec, semantic_mapping)
        
        try:
            response = Generation.call(
                model=self.model,
                prompt=prompt,
                temperature=self.temperature,
                max_tokens=800
            )
            
            if response.status_code != 200:
                raise Exception(f"LLM调用失败: {response.code} - {response.message}")
            
            # 提取DSL代码
            dsl_code = self._extract_dsl_code(response.output.text)
            logger.debug(f"生成的DSL代码:\n{dsl_code}")
            
            return dsl_code
            
        except Exception as e:
            logger.error(f"DSL生成失败: {e}")
            # 返回默认DSL
            return self._get_default_dsl(table_spec)
    
    async def _validate_and_fix(self, dsl_code: str) -> tuple[str, Dict[str, Any]]:
        """验证并修复DSL代码"""
        
        retry_count = 0
        current_code = dsl_code
        
        while retry_count < self.max_retries:
            try:
                # 使用Proofic验证
                self.log_progress(f"验证DSL代码 (第{retry_count + 1}次)")
                validation = await self.proofic.validate_dsl(current_code)
                
                if validation.valid:
                    self.log_progress("✅ DSL验证通过")
                    return current_code, validation.model_dump()
                
                # 验证失败，尝试修复
                self.log_progress(f"⚠️ DSL验证失败，尝试修复")
                logger.warning(f"验证错误: {validation.diagnostics}")
                
                # 使用LLM根据错误信息修复
                current_code = await self._fix_with_llm(
                    current_code, 
                    validation.diagnostics
                )
                
                retry_count += 1
                
            except Exception as e:
                logger.error(f"验证过程出错: {e}")
                retry_count += 1
        
        # 达到最大重试次数，返回最后的代码和验证结果
        logger.error(f"DSL生成失败，已重试{self.max_retries}次")
        validation = await self.proofic.validate_dsl(current_code)
        return current_code, validation.model_dump()
    
    async def _fix_with_llm(
        self, 
        dsl_code: str, 
        diagnostics: List
    ) -> str:
        """使用LLM修复DSL错误"""
        
        errors_text = self._format_diagnostics(diagnostics)
        
        prompt = f"""以下DSL代码存在错误，请修复：

```tdsl
{dsl_code}
```

错误信息：
{errors_text}

请根据错误信息修复DSL代码，只返回修复后的完整DSL代码，不要其他解释。

修复后的DSL代码："""
        
        try:
            response = Generation.call(
                model=self.model,
                prompt=prompt,
                temperature=self.temperature,
                max_tokens=800
            )
            
            if response.status_code == 200:
                fixed_code = self._extract_dsl_code(response.output.text)
                logger.debug(f"修复后的DSL代码:\n{fixed_code}")
                return fixed_code
            else:
                logger.warning("LLM修复失败，返回原代码")
                return dsl_code
                
        except Exception as e:
            logger.error(f"DSL修复失败: {e}")
            return dsl_code
    
    def _build_generation_prompt(
        self, 
        table_spec: Dict[str, Any],
        semantic_mapping: Dict[str, Any]
    ) -> str:
        """构建DSL生成prompt"""
        
        # 提取表格信息
        title = table_spec.get("title", "表格")
        table_type = table_spec.get("table_type", "summary")
        rows = table_spec.get("rows", [])
        columns = table_spec.get("columns", [])
        statistics = table_spec.get("statistics", [])
        
        # 根据表格类型选择Pattern
        pattern = semantic_mapping.get("pattern", table_type)
        
        return f"""你是一个临床表格DSL代码生成专家。请根据以下表格规格生成DSL代码。

表格信息：
- 标题: {title}
- 类型: {table_type}
- 行变量: {', '.join(rows)}
- 列变量: {', '.join(columns)}
- 统计量: {', '.join(statistics)}

DSL语法规则：
1. 使用summary语法块表示描述性统计表
2. population: 指定人群（如ITT, PP, Safety）
3. grouping: 指定分组变量（如treatment, visit）
4. variables: 指定分析变量（逗号分隔）
5. statistics: 指定统计量（逗号分隔）

示例：
```tdsl
summary {{
    population: ITT
    grouping: treatment
    variables: age, gender, race
    statistics: n, mean, sd, median, min, max
}}
```

请生成对应的DSL代码（只返回代码，不要解释）："""
    
    def _extract_dsl_code(self, text: str) -> str:
        """从LLM响应中提取DSL代码"""
        
        # 尝试提取代码块
        if "```tdsl" in text:
            start = text.find("```tdsl") + 7
            end = text.find("```", start)
            return text[start:end].strip()
        elif "```" in text:
            start = text.find("```") + 3
            end = text.find("```", start)
            return text[start:end].strip()
        else:
            # 没有代码块标记，返回整个文本
            return text.strip()
    
    def _format_diagnostics(self, diagnostics: List) -> str:
        """格式化诊断信息"""
        
        if not diagnostics:
            return "无错误信息"
        
        errors = []
        for i, diag in enumerate(diagnostics, 1):
            severity = diag.get("severity", "error")
            message = diag.get("message", "未知错误")
            line = diag.get("line")
            
            error_text = f"{i}. [{severity}] {message}"
            if line:
                error_text += f" (行{line})"
            errors.append(error_text)
        
        return "\n".join(errors)
    
    def _get_default_dsl(self, table_spec: Dict[str, Any]) -> str:
        """获取默认DSL代码"""
        
        rows = table_spec.get("rows", ["age", "gender"])
        statistics = table_spec.get("statistics", ["n", "mean", "sd"])
        
        variables = ", ".join(rows[:3])  # 最多3个变量
        stats = ", ".join(statistics[:5])  # 最多5个统计量
        
        return f"""summary {{
    population: ITT
    grouping: treatment
    variables: {variables}
    statistics: {stats}
}}"""
