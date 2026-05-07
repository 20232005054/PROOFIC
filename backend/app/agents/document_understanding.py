"""
文档理解Agent - 从SAP文本中提取表格规格
"""

import os
import json
from typing import Dict, Any
from loguru import logger
from dashscope import Generation

from .base import BaseAgent
from app.models.schemas import TableSpec


class DocumentUnderstandingAgent(BaseAgent):
    """文档理解Agent - 使用LLM从SAP文本提取表格规格"""
    
    def __init__(self):
        super().__init__("DocumentUnderstanding")
        self.model = "qwen-max"
        self.temperature = 0.1
    
    async def execute(self, input_data: Dict[str, Any]) -> Dict[str, Any]:
        """
        从SAP文本中提取表格规格
        
        Input:
            - sap_text: SAP文本内容
            
        Output:
            - table_spec: 表格规格对象
        """
        sap_text = input_data.get("sap_text", "")
        self.log_progress(f"开始解析SAP文档，长度: {len(sap_text)}")
        
        # 使用LLM提取表格结构
        table_spec_dict = await self._extract_with_llm(sap_text)
        
        # 验证并创建TableSpec对象
        try:
            table_spec = TableSpec(**table_spec_dict)
            self.log_progress("表格规格提取完成")
            
            return {
                "table_spec": table_spec.model_dump()
            }
        except Exception as e:
            logger.error(f"表格规格验证失败: {e}")
            raise ValueError(f"提取的表格规格格式不正确: {e}")
    
    async def _extract_with_llm(self, sap_text: str) -> Dict[str, Any]:
        """使用LLM提取表格规格"""
        
        prompt = self._build_extraction_prompt(sap_text)
        
        try:
            response = Generation.call(
                model=self.model,
                prompt=prompt,
                temperature=self.temperature,
                max_tokens=1000
            )
            
            if response.status_code != 200:
                raise Exception(f"LLM调用失败: {response.code} - {response.message}")
            
            # 提取JSON结果
            result_text = response.output.text
            table_spec = self._parse_json_response(result_text)
            
            logger.debug(f"提取的表格规格: {table_spec}")
            return table_spec
            
        except Exception as e:
            logger.error(f"LLM提取失败: {e}")
            # 返回默认结构
            return self._get_default_spec()
    
    def _build_extraction_prompt(self, sap_text: str) -> str:
        """构建提取prompt（优化版 - 更精确的指令）"""
        
        return f"""你是临床试验统计分析计划（SAP）文档分析专家，精通临床表格规格提取。

# 任务目标
从SAP文本中精确提取表格规格信息，为后续DSL代码生成提供准确的输入。

# SAP文本
```
{sap_text}
```

# 提取要求

## 1. title（表格标题）
- 提取完整的表格标题
- 保持原文格式（包括表格编号）
- 示例："Table 14.1.1 Demographic and Baseline Characteristics"

## 2. description（表格描述）
- 简短说明表格内容（1-2句话）
- 概括表格的主要目的
- 示例："汇总安全性人群的人口统计学和基线特征"

## 3. table_type（表格类型）
选择最合适的类型：
- **demographics**: 人口统计学、基线特征
- **efficacy**: 疗效分析、终点分析
- **safety**: 安全性、不良事件
- **laboratory**: 实验室检查
- **vitals**: 生命体征
- **exposure**: 暴露量、用药情况
- **disposition**: 受试者处置
- **listing**: 数据清单

## 4. rows（行变量）
- 提取所有行维度的变量
- 保持原文名称（中文或英文）
- 示例：["Age (years)", "Sex", "Race", "Weight (kg)", "Height (cm)"]

## 5. columns（列变量）
- 提取所有列维度的变量
- 通常是分组变量（治疗组、访视等）
- 示例：["Drug A", "Drug B", "Placebo", "Total"]

## 6. statistics（统计量）
提取明确提到的统计量，常见的包括：
- 描述统计：n, mean, sd, median, q1, q3, min, max
- 频数统计：count, percent (%)
- 推断统计：difference, ci95, p_value, hr, or
- 避免使用泛指词（如"描述性统计"）

# 输出格式
严格按照以下JSON格式返回，不要添加任何解释：

```json
{{
  "title": "表格标题",
  "description": "表格描述",
  "table_type": "表格类型",
  "rows": ["行变量1", "行变量2", "..."],
  "columns": ["列变量1", "列变量2", "..."],
  "statistics": ["统计量1", "统计量2", "..."]
}}
```

# 注意事项
1. 如果某个字段信息不明确，使用合理的默认值
2. 变量名保持原文（不要翻译）
3. 统计量要具体明确
4. 只返回JSON，不要markdown代码块标记
5. 确保JSON格式正确（可解析）

请开始提取："""
    
    def _parse_json_response(self, text: str) -> Dict[str, Any]:
        """从LLM响应中解析JSON"""
        
        # 尝试提取JSON代码块
        if "```json" in text:
            start = text.find("```json") + 7
            end = text.find("```", start)
            json_text = text[start:end].strip()
        elif "```" in text:
            start = text.find("```") + 3
            end = text.find("```", start)
            json_text = text[start:end].strip()
        else:
            json_text = text.strip()
        
        try:
            return json.loads(json_text)
        except json.JSONDecodeError as e:
            logger.warning(f"JSON解析失败: {e}, 使用默认值")
            return self._get_default_spec()
    
    def _get_default_spec(self) -> Dict[str, Any]:
        """获取默认表格规格"""
        return {
            "title": "临床表格",
            "description": "临床试验数据表格",
            "table_type": "summary",
            "rows": ["变量1", "变量2"],
            "columns": ["组别1", "组别2", "总计"],
            "statistics": ["n", "mean", "sd"]
        }
