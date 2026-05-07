"""
DSL生成Agent - 生成并验证DSL代码（重构版）
"""

import os
import json
from typing import Dict, Any, List, Optional
from loguru import logger
from dashscope import Generation

from .base import BaseAgent
from app.tools.proofic_client import ProoficClient
from app.tools.dsl_templates import get_template, fill_template
from app.tools.variable_mapping import (
    map_variables_list,
    infer_dataset_from_variables,
    infer_population_from_context,
    map_variable,
)
from app.tools.few_shot_loader import format_few_shot_prompt
from app.config.settings import settings
from app.utils.error_handler import (
    retry_on_failure,
    handle_llm_error,
    AgentError,
    LLMError,
    ValidationError,
    format_error_response,
)


class DSLGenerationAgent(BaseAgent):
    """DSL生成Agent - 使用真实的Proofic DSL语法生成代码"""
    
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
            - generation_method: 生成方法（template/llm）
        """
        try:
            table_spec = input_data.get("table_spec", {})
            semantic_mapping = input_data.get("semantic_mapping", {})
            
            self.log_progress("开始生成DSL代码")
            
            # 策略1: 优先尝试使用模板生成
            dsl_code = self._try_template_generation(table_spec, semantic_mapping)
            generation_method = "template"
            
            # 策略2: 如果模板生成失败，使用LLM生成
            if not dsl_code or not self._validate_dsl_structure(dsl_code):
                self.log_progress("模板生成不完整，使用LLM生成")
                dsl_code = await self._generate_with_llm_retry(table_spec, semantic_mapping)
                generation_method = "llm"
            
            # 验证DSL代码
            validation_result = self._validate_dsl_code(dsl_code)
            
            if not validation_result["valid"]:
                logger.warning(f"DSL验证失败: {validation_result['message']}")
                # 如果验证失败，尝试使用默认DSL
                self.log_progress("DSL验证失败，使用默认DSL")
                dsl_code = self._get_default_dsl(table_spec, semantic_mapping)
                validation_result = self._validate_dsl_code(dsl_code)
                generation_method = "default"
            
            self.log_progress(f"DSL代码生成完成（方法: {generation_method}）")
            
            return {
                "dsl_code": dsl_code,
                "validation_result": validation_result,
                "generation_method": generation_method
            }
            
        except Exception as e:
            logger.error(f"DSL生成失败: {e}")
            # 返回错误响应和默认DSL
            return {
                "dsl_code": self._get_default_dsl(input_data.get("table_spec", {}), input_data.get("semantic_mapping", {})),
                "validation_result": {
                    "valid": False,
                    "message": f"DSL生成失败: {str(e)}"
                },
                "generation_method": "fallback",
                "error": format_error_response(e, self.name)
            }
    
    
    def _try_template_generation(
        self, 
        table_spec: Dict[str, Any],
        semantic_mapping: Dict[str, Any]
    ) -> Optional[str]:
        """
        尝试使用模板生成DSL代码
        
        Returns:
            DSL代码，如果模板不适用返回None
        """
        pattern = semantic_mapping.get("pattern_id", "")
        if not pattern:
            return None
        
        # 获取模板
        template = get_template(pattern)
        if not template:
            logger.warning(f"Pattern '{pattern}' 没有模板")
            return None
        
        try:
            # 准备模板变量
            template_vars = self._prepare_template_variables(table_spec, semantic_mapping)
            
            # 填充模板
            dsl_code = fill_template(pattern, **template_vars)
            
            logger.info(f"使用模板生成DSL成功: {pattern}")
            return dsl_code
            
        except Exception as e:
            logger.warning(f"模板生成失败: {e}")
            return None
    
    def _prepare_template_variables(
        self,
        table_spec: Dict[str, Any],
        semantic_mapping: Dict[str, Any]
    ) -> Dict[str, str]:
        """准备模板变量"""
        
        # 提取基本信息
        title = table_spec.get("title", "Table")
        table_type = table_spec.get("table_type", "summary")
        rows = table_spec.get("rows", [])
        columns = table_spec.get("columns", [])
        
        # 映射变量名
        mapped_rows = map_variables_list(rows) if rows else ["AGE", "SEX"]
        mapped_columns = map_variables_list(columns) if columns else []
        
        # 推断数据集和人群
        dataset = infer_dataset_from_variables(mapped_rows)
        population = infer_population_from_context(table_type, dataset)
        
        # 确定分组变量
        grouping = map_variable(columns[0]) if columns else "TRT01A"
        if not grouping:
            grouping = "TRT01A"
        
        # 确定分析变量
        variables = "+".join(mapped_rows[:6])  # 最多6个变量
        
        # 确定主变量（用于contrast和model）
        variable = mapped_rows[0] if mapped_rows else "CHG"
        
        # 确定访视变量
        visit = "AVISIT"
        visit_value = "Week 12"
        
        # 确定对照组
        reference = "Placebo"
        comparator = "Drug A"
        
        # 确定统计方法
        method = "ttest.independent"
        
        # 确定判定类型
        decision_type = "superiority"
        direction = "lower_better"
        margin = "0"
        alpha = "0.025"
        sidedness = "one_sided"
        
        return {
            "title": title,
            "variables": variables,
            "variable": variable,
            "grouping": grouping,
            "dataset": dataset,
            "population": population,
            "visit": visit,
            "visit_value": visit_value,
            "reference": reference,
            "comparator": comparator,
            "method": method,
            "decision_type": decision_type,
            "direction": direction,
            "margin": margin,
            "alpha": alpha,
            "sidedness": sidedness,
        }
    
    
    @retry_on_failure(max_retries=3, delay=1.0, backoff=2.0)
    @handle_llm_error
    async def _generate_with_llm_retry(
        self, 
        table_spec: Dict[str, Any],
        semantic_mapping: Dict[str, Any]
    ) -> str:
        """使用LLM生成DSL代码（带重试和错误处理）"""
        return await self._generate_with_llm(table_spec, semantic_mapping)
    
    async def _generate_with_llm(
        self, 
        table_spec: Dict[str, Any],
        semantic_mapping: Dict[str, Any]
    ) -> str:
        """使用LLM生成DSL代码（使用真实的Proofic DSL语法）"""
        
        prompt = self._build_generation_prompt(table_spec, semantic_mapping)
        
        try:
            response = Generation.call(
                model=self.model,
                prompt=prompt,
                temperature=self.temperature,
                max_tokens=1000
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
            return self._get_default_dsl(table_spec, semantic_mapping)
    
    
    def _validate_dsl_structure(self, dsl_code: str) -> bool:
        """
        验证DSL代码的基本结构
        
        Returns:
            True if valid, False otherwise
        """
        if not dsl_code or not dsl_code.strip():
            return False
        
        # 检查必需元素
        required_elements = ["use ", "title ", "end"]
        for element in required_elements:
            if element not in dsl_code:
                logger.warning(f"DSL缺少必需元素: {element}")
                return False
        
        # 检查语法类型
        syntax_types = ["summary ", "contrast ", "model ", "listing "]
        if not any(syntax in dsl_code for syntax in syntax_types):
            logger.warning("DSL缺少语法类型（summary/contrast/model/listing）")
            return False
        
        # 检查变量名格式（应该是大写）
        lines = dsl_code.split('\n')
        for line in lines:
            # 检查是否有小写的变量名（排除关键字）
            if 'use ' in line or 'by ' in line:
                # 简单检查：如果有连续的小写字母后跟逗号或空格，可能是错误的变量名
                import re
                if re.search(r'\b[a-z]{3,}\b', line) and 'pattern' not in line and 'method' not in line:
                    logger.warning(f"可能包含小写变量名: {line.strip()}")
                    # 不直接返回False，因为可能是合法的关键字
        
        return True
    
    def _validate_dsl_code(self, dsl_code: str) -> Dict[str, Any]:
        """
        验证DSL代码
        
        Returns:
            验证结果字典
        """
        validation_result = {
            "valid": False,
            "has_required_elements": False,
            "has_syntax_type": False,
            "has_proper_format": False,
            "issues": [],
            "message": ""
        }
        
        if not dsl_code or not dsl_code.strip():
            validation_result["issues"].append("DSL代码为空")
            validation_result["message"] = "DSL代码为空"
            return validation_result
        
        # 检查必需元素
        required_elements = {
            "use ": "数据集声明",
            "title ": "标题",
            "end": "结束标记"
        }
        
        missing_elements = []
        for element, desc in required_elements.items():
            if element not in dsl_code:
                missing_elements.append(desc)
        
        if missing_elements:
            validation_result["issues"].append(f"缺少必需元素: {', '.join(missing_elements)}")
        else:
            validation_result["has_required_elements"] = True
        
        # 检查语法类型
        syntax_types = ["summary ", "contrast ", "model ", "listing "]
        if any(syntax in dsl_code for syntax in syntax_types):
            validation_result["has_syntax_type"] = True
        else:
            validation_result["issues"].append("缺少语法类型（summary/contrast/model/listing）")
        
        # 检查格式
        if "end" in dsl_code and dsl_code.strip().endswith("end"):
            validation_result["has_proper_format"] = True
        else:
            validation_result["issues"].append("格式不正确（应以'end'结束）")
        
        # 综合判断
        validation_result["valid"] = (
            validation_result["has_required_elements"] and
            validation_result["has_syntax_type"] and
            validation_result["has_proper_format"]
        )
        
        if validation_result["valid"]:
            validation_result["message"] = "DSL代码验证通过"
        else:
            validation_result["message"] = f"DSL代码验证失败: {'; '.join(validation_result['issues'])}"
        
        return validation_result
    
    # 注意：_validate_and_fix 和 _fix_with_llm 方法已移除
    # 原因：Proofic是WASM引擎，在前端浏览器中运行
    # 后端Agent只负责生成DSL，验证由前端WASM完成
    

    
    def _build_generation_prompt(
        self, 
        table_spec: Dict[str, Any],
        semantic_mapping: Dict[str, Any]
    ) -> str:
        """构建DSL生成prompt（优化版 - 更清晰的指令和约束）"""
        
        # 提取表格信息
        title = table_spec.get("title", "表格")
        table_type = table_spec.get("table_type", "summary")
        rows = table_spec.get("rows", [])
        columns = table_spec.get("columns", [])
        statistics = table_spec.get("statistics", [])
        
        # 获取Pattern信息
        pattern = semantic_mapping.get("pattern_id", table_type)
        pattern_name = semantic_mapping.get("pattern_name", "")
        confidence = semantic_mapping.get("confidence", 0.0)
        
        # 获取Few-shot示例
        few_shot_examples = format_few_shot_prompt(pattern, limit=2)
        
        # 如果没有Pattern特定的示例，使用通用示例
        if not few_shot_examples.strip():
            few_shot_examples = format_few_shot_prompt(None, limit=2)
        
        return f"""你是Proofic DSL代码生成专家，精通临床统计表格的DSL编写。你的任务是根据表格规格生成标准的Proofic DSL代码。

# 核心原则
1. 严格遵循Proofic DSL v1语法规范
2. 使用CDISC标准变量名（必须大写）
3. 确保代码可以被Proofic WASM成功编译
4. 优先使用已验证的Pattern模板

# DSL语法规范

## 四种主要语法类型
- summary: 描述性统计（均值、标准差、频数等）
- contrast: 组间对比（差值、置信区间、p值）
- model: 模型分析（ANCOVA、MMRM、Cox回归等）
- listing: 数据清单（受试者级别的明细数据）

## 必需元素（缺一不可）
```tdsl
<syntax_type> <variables> [by <grouping>]
  use <DATASET>           # 数据集名称（ADSL/ADEFF/ADAE/ADLB等）
  pattern <pattern_id>    # Pattern类型
  title "<表格标题>"       # 表格标题（双引号）
  [可选元素...]
end                       # 结束标记
```

## 常用可选元素
- population <FLAG>: 分析人群（SAFFL/ITTFL/EFFFL）
- where <条件>: 数据过滤（例如：where AVISIT = "Week 12"）
- visit <变量>: 访视维度（例如：visit AVISIT）
- method <方法>: 统计方法（例如：method ttest.independent）
- report <输出项>: 输出统计量（例如：report n, mean, sd, ci95, p_value）
- layout <布局>: 投影模式（例如：layout baseline_standard_layout）
- stats <统计量>: 统计量配置（例如：stats continuous=mean_sd categorical=n_pct）

## 变量命名规则
1. 使用CDISC标准变量名（大写）：AGE, SEX, RACE, TRT01A, CHG, AVAL等
2. 多个变量用 + 连接：AGE+SEX+RACE
3. 分组用 by 关键字：by TRT01A
4. 避免使用小写或中文变量名

## 数据集映射
- ADSL: 受试者级数据（人口统计学、基线特征）
- ADEFF: 疗效数据（主要/次要终点）
- ADAE: 不良事件数据
- ADLB: 实验室检查数据
- ADVS: 生命体征数据
- ADCM: 合并用药数据
- ADTTE: 生存数据

# Few-shot示例

{few_shot_examples}

# 当前任务

## 表格规格
- **标题**: {title}
- **类型**: {table_type}
- **Pattern**: {pattern_name} ({pattern})
  - 匹配置信度: {confidence:.2%}
- **行变量**: {', '.join(rows) if rows else '未指定'}
- **列变量**: {', '.join(columns) if columns else '未指定'}
- **统计量**: {', '.join(statistics) if statistics else '未指定'}

## 生成要求
1. **语法类型选择**:
   - 如果是描述统计 → 使用 summary
   - 如果是组间对比 → 使用 contrast
   - 如果是模型分析 → 使用 model
   - 如果是数据清单 → 使用 listing

2. **变量处理**:
   - 将中文变量名映射为CDISC标准变量名
   - 将小写变量名转换为大写
   - 使用 + 连接多个变量
   - 示例：["年龄", "性别"] → AGE+SEX

3. **数据集推断**:
   - 人口统计学变量（AGE, SEX, RACE）→ ADSL
   - 疗效变量（CHG, AVAL, BASE）→ ADEFF
   - 不良事件变量（AEDECOD, AESOC）→ ADAE
   - 实验室变量（LBTEST, LBSTRESN）→ ADLB

4. **Pattern匹配**:
   - 优先使用匹配的Pattern: {pattern}
   - 确保Pattern与语法类型一致
   - 如果不确定，使用通用Pattern

5. **质量检查**:
   - 必须包含：use, pattern, title, end
   - 变量名必须大写
   - 语法必须正确
   - 可以被Proofic编译

## 输出格式
只返回DSL代码，不要任何解释或注释。代码应该：
- 以语法类型开头（summary/contrast/model/listing）
- 包含所有必需元素
- 以 end 结束
- 格式清晰，缩进一致

请生成DSL代码："""
    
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
    

    
    def _get_default_dsl(
        self, 
        table_spec: Dict[str, Any],
        semantic_mapping: Dict[str, Any] = None
    ) -> str:
        """
        获取默认DSL代码（使用真实的Proofic DSL语法）
        
        当LLM生成失败时，返回一个基本的可用DSL代码
        """
        
        # 提取基本信息
        title = table_spec.get("title", "Demographic and Baseline Characteristics")
        table_type = table_spec.get("table_type", "summary")
        rows = table_spec.get("rows", [])
        columns = table_spec.get("columns", [])
        
        # 映射变量名
        mapped_rows = map_variables_list(rows) if rows else ["AGE", "SEX", "RACE"]
        mapped_columns = map_variables_list(columns) if columns else []
        
        # 确定分组变量
        grouping = mapped_columns[0] if mapped_columns else "TRT01A"
        
        # 确定分析变量
        variables = "+".join(mapped_rows[:6])  # 最多6个变量
        
        # 推断数据集
        dataset = infer_dataset_from_variables(mapped_rows)
        
        # 推断人群
        population = infer_population_from_context(table_type, dataset)
        
        # 根据表格类型选择Pattern
        if semantic_mapping:
            pattern = semantic_mapping.get("pattern_id", "baseline_characteristics")
        else:
            # 默认Pattern映射
            pattern_map = {
                "summary": "baseline_characteristics",
                "contrast": "change_from_baseline_contrast",
                "model": "ancova_effect_table",
                "listing": "adverse_event_listing"
            }
            pattern = pattern_map.get(table_type, "baseline_characteristics")
        
        # 生成默认DSL代码
        if table_type == "contrast":
            # 对比表格
            return f"""contrast CHG by TRT01A
  use {dataset}
  population {population}
  pattern change_from_baseline_contrast
  title "{title}"
  where AVISIT = "Week 12"
  method ttest.independent
  report n, mean, sd, diff, ci95, p_value
end"""
        
        elif table_type == "model":
            # 模型表格
            return f"""model CHG ~ TRT01A + BASE
  use {dataset}
  population {population}
  pattern ancova_effect_table
  title "{title}"
  where AVISIT = "Week 12"
  method ancova
  report estimate, se, ci95, p_value
end"""
        
        elif table_type == "listing":
            # 清单表格
            return f"""listing USUBJID+AEDECOD+AESTDTC+AEENDTC+AESEV
  use ADAE
  population SAFFL
  pattern adverse_event_listing
  title "{title}"
  sort USUBJID, AESTDTC
end"""
        
        else:
            # 默认：描述统计表格
            return f"""summary {variables} by {grouping}
  use {dataset}
  population {population}
  pattern {pattern}
  title "{title}"
  report n, mean, sd, median, min, max
end"""
