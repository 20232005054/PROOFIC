"""
Pattern Registry API
"""

from fastapi import APIRouter, HTTPException, Query
from typing import List, Optional
from loguru import logger

from app.tools.pattern_registry import PatternRegistry

router = APIRouter()
pattern_registry = PatternRegistry()


@router.get("/patterns")
async def list_patterns(
    grammar_kind: Optional[str] = Query(None, description="Grammar kind filter"),
    clinical_domain: Optional[str] = Query(None, description="Clinical domain filter"),
    search: Optional[str] = Query(None, description="Search query")
):
    """
    获取Pattern列表
    
    Query Parameters:
    - grammar_kind: 过滤grammar kind (summary/contrast/model/listing)
    - clinical_domain: 过滤临床领域 (demography/efficacy/safety等)
    - search: 搜索关键词
    """
    try:
        if search:
            patterns = pattern_registry.search_patterns(search)
        elif grammar_kind:
            patterns = pattern_registry.get_patterns_by_kind(grammar_kind)
        elif clinical_domain:
            patterns = pattern_registry.get_patterns_by_domain(clinical_domain)
        else:
            patterns = pattern_registry.get_all_patterns()
        
        return {
            "total": len(patterns),
            "patterns": patterns
        }
    except Exception as e:
        logger.error(f"获取Pattern列表失败: {e}")
        raise HTTPException(status_code=500, detail=str(e))


@router.get("/patterns/{pattern_key}")
async def get_pattern(pattern_key: str):
    """获取指定Pattern的详细信息"""
    try:
        pattern = pattern_registry.get_pattern(pattern_key)
        if not pattern:
            raise HTTPException(status_code=404, detail=f"Pattern '{pattern_key}' not found")
        
        return pattern
    except HTTPException:
        raise
    except Exception as e:
        logger.error(f"获取Pattern失败: {e}")
        raise HTTPException(status_code=500, detail=str(e))


@router.post("/patterns/match")
async def match_pattern(request: dict):
    """
    匹配最佳Pattern
    
    Request Body:
    {
        "table_type": "demographics",
        "variables": ["age", "gender", "race"],
        "clinical_context": "baseline characteristics"
    }
    """
    try:
        table_type = request.get("table_type", "summary")
        variables = request.get("variables", [])
        clinical_context = request.get("clinical_context")
        
        candidates = pattern_registry.match_pattern(
            table_type=table_type,
            variables=variables,
            clinical_context=clinical_context
        )
        
        return {
            "total": len(candidates),
            "candidates": [
                {
                    "pattern_key": c["pattern"]["key"],
                    "label": c["pattern"]["label"],
                    "grammar_kind": c["pattern"]["grammar_kind"],
                    "clinical_domain": c["pattern"]["clinical_domain"],
                    "confidence": c["confidence"],
                    "score": c["score"]
                }
                for c in candidates
            ]
        }
    except Exception as e:
        logger.error(f"Pattern匹配失败: {e}")
        raise HTTPException(status_code=500, detail=str(e))


@router.get("/patterns/stats/summary")
async def get_pattern_stats():
    """获取Pattern统计信息"""
    try:
        all_patterns = pattern_registry.get_all_patterns()
        
        # 按grammar kind统计
        by_kind = {}
        for pattern in all_patterns:
            kind = pattern["grammar_kind"]
            by_kind[kind] = by_kind.get(kind, 0) + 1
        
        # 按clinical domain统计
        by_domain = {}
        for pattern in all_patterns:
            domain = pattern["clinical_domain"]
            by_domain[domain] = by_domain.get(domain, 0) + 1
        
        # 按maturity统计
        by_maturity = {}
        for pattern in all_patterns:
            maturity = pattern["maturity"]
            by_maturity[maturity] = by_maturity.get(maturity, 0) + 1
        
        return {
            "total": len(all_patterns),
            "by_grammar_kind": by_kind,
            "by_clinical_domain": by_domain,
            "by_maturity": by_maturity
        }
    except Exception as e:
        logger.error(f"获取Pattern统计失败: {e}")
        raise HTTPException(status_code=500, detail=str(e))
