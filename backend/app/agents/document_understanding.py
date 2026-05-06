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
        """构建提取prompt"""
        
        return f"""你是一个临床试验SAP文档分析专家。请从以下SAP文本中提取表格规格信息。

SAP文本：
{sap_text}

请提取以下信息并以JSON格式返回：
1. title: 表格标题
2. description: 表格描述（简短说明）
3. table_type: 表格类型（demographics/efficacy/safety/listing等）
4. rows: 行变量列表（数组）
5. columns: 列变量列表（数组）
6. statistics: 统计量列表（数组，如n, mean, sd, median, min, max, p-value等）

返回格式示例：
```json
{{
  "title": "人口统计学特征表",
  "description": "基线人口统计学特征",
  "table_type": "demographics",
  "rows": ["年龄", "性别", "种族"],
  "columns": ["治疗组A", "治疗组B", "总计"],
  "statistics": ["n", "mean", "sd", "median", "min", "max"]
}}
```

注意：
- 只返回JSON，不要其他解释
- 如果信息不明确，使用合理的默认值
- 统计量要具体（不要用"描述性统计"这种泛指）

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
