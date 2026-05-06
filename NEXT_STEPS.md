# 下一步行动计划

## ✅ 已完成（Day 1-3）

- ✅ Day 1: 学习真实的Proofic DSL语法
- ✅ Day 2: 创建模板库、变量映射、Few-shot示例
- ✅ Day 3: 重写DSL生成Agent

## 🎯 当前状态

**DSL生成Agent已完全重写：**
- 使用真实的Proofic DSL语法
- 实现模板优先策略
- 集成Few-shot学习
- 添加DSL验证功能
- 所有单元测试通过 ✅

## 🚀 下一步：端到端测试（Day 4-5）

### 步骤1: 启动服务

**后端服务：**
```bash
cd backend
venv\Scripts\activate
uvicorn app.main:app --reload --host 0.0.0.0 --port 8000
```

**前端服务：**
```bash
cd apps/report-web
npm run dev
```

### 步骤2: 测试完整工作流

1. **打开前端页面**
   - 访问：http://localhost:5173
   - 进入：Agent Generation 页面

2. **上传SAP文档**
   - 使用真实的SAP文档（或测试文档）
   - 点击"Upload SAP"按钮

3. **运行Agent生成流程**
   - 点击"Generate DSL"按钮
   - 观察Agent执行过程：
     - 文档理解Agent
     - 语义映射Agent
     - DSL生成Agent ← **重点关注**
     - 优化Agent
     - 审核Agent

4. **查看生成的DSL代码**
   - 在Agent Monitor面板查看DSL生成Agent的输出
   - 检查生成的DSL代码是否符合Proofic语法
   - 检查是否包含所有必需元素（use, pattern, title, end）

5. **在Proofic WASM中验证**
   - 复制生成的DSL代码
   - 进入：Fabric Workspace 页面
   - 粘贴DSL代码到编辑器
   - 点击"Compile"按钮
   - 查看编译结果：
     - ✅ 成功：DSL语法正确
     - ❌ 失败：查看错误信息，调整Agent

6. **查看生成的表格**
   - 如果编译成功，查看生成的表格
   - 检查表格结构是否符合预期
   - 检查数据是否正确

### 步骤3: 测试不同类型的表格

**测试用例：**

1. **基线特征表（summary）**
   - SAP描述：人口统计学和基线特征
   - 预期Pattern：baseline_characteristics
   - 预期语法：`summary AGE+SEX+RACE by TRT01A`

2. **疗效对比表（contrast）**
   - SAP描述：基线变化的组间对比
   - 预期Pattern：change_from_baseline_contrast
   - 预期语法：`contrast CHG by TRT01A`

3. **ANCOVA分析表（model）**
   - SAP描述：协方差分析
   - 预期Pattern：ancova_effect_table
   - 预期语法：`model CHG ~ TRT01A + BASE`

4. **不良事件清单（listing）**
   - SAP描述：不良事件清单
   - 预期Pattern：adverse_event_listing
   - 预期语法：`listing USUBJID+AEDECOD+...`

### 步骤4: 调整和优化

**如果生成的DSL有问题：**

1. **检查生成方法**
   - 查看是使用模板生成还是LLM生成
   - 如果是模板生成，检查模板是否正确
   - 如果是LLM生成，检查Prompt是否合理

2. **调整模板**
   - 文件：`backend/app/tools/dsl_templates.py`
   - 根据Proofic编译错误调整模板
   - 运行测试：`python backend/test_dsl_syntax.py`

3. **调整变量映射**
   - 文件：`backend/app/tools/variable_mapping.py`
   - 添加新的变量映射规则
   - 调整数据集推断逻辑
   - 调整人群推断逻辑

4. **调整Prompt**
   - 文件：`backend/app/agents/dsl_generation.py`
   - 方法：`_build_generation_prompt()`
   - 根据LLM生成的问题调整Prompt
   - 添加更多约束和示例

5. **添加Few-shot示例**
   - 文件：`backend/knowledge/few_shot_examples.json`
   - 添加更多高质量的DSL示例
   - 覆盖更多Pattern类型

### 步骤5: 记录测试结果

**创建测试报告：**
```markdown
# DSL生成Agent测试报告

## 测试环境
- 后端：Python 3.13.2 + FastAPI
- 前端：React + Vite
- Proofic WASM：已编译

## 测试用例

### 用例1: 基线特征表
- SAP描述：...
- 生成的DSL：...
- 编译结果：✅/❌
- 问题：...
- 解决方案：...

### 用例2: 疗效对比表
- ...

## 总结
- 成功率：X/Y
- 主要问题：...
- 改进建议：...
```

## 📋 检查清单

### 测试前检查
- [ ] 后端服务正常运行（http://localhost:8000）
- [ ] 前端服务正常运行（http://localhost:5173）
- [ ] Proofic WASM已编译（3个模块）
- [ ] 数据库连接正常（PostgreSQL + Redis）
- [ ] API Key已配置（DASHSCOPE_API_KEY）

### 测试中检查
- [ ] 文档理解Agent正常工作
- [ ] 语义映射Agent正常工作
- [ ] DSL生成Agent使用真实语法
- [ ] 生成的DSL包含必需元素
- [ ] 生成的DSL使用CDISC变量名
- [ ] Proofic WASM能成功编译
- [ ] 生成的表格结构正确

### 测试后检查
- [ ] 记录测试结果
- [ ] 识别问题和改进点
- [ ] 更新文档
- [ ] 提交代码（如果需要）

## 🎯 成功标准

### 最低标准（必须达到）
- [ ] 生成的DSL能被Proofic WASM成功编译
- [ ] 使用正确的CDISC变量名
- [ ] 包含必需的元素（use, pattern, title, end）
- [ ] 符合Pattern的基本结构

### 理想标准（努力达到）
- [ ] 生成的DSL与Proofic示例高度相似
- [ ] 能处理复杂的表格结构
- [ ] 自动推断正确的数据集和人群
- [ ] 生成的表格可以直接使用
- [ ] 成功率 > 80%

## 📚 参考文档

- `DSL_FIX_PROGRESS.md` - 修复进度文档
- `backend/DSL_AGENT_REWRITE_SUMMARY.md` - 重写总结
- `58-dsl-v1-pattern-registry-plan.md` - DSL规范文档
- `backend/knowledge/dsl_examples.md` - DSL示例库

## 💡 提示

1. **先测试简单的表格**
   - 从基线特征表开始
   - 逐步测试更复杂的表格

2. **关注编译错误**
   - Proofic WASM的错误信息很有价值
   - 根据错误信息调整模板和Prompt

3. **使用模板优先**
   - 模板生成更快、更准确
   - 优先完善模板库

4. **记录所有问题**
   - 记录每个问题和解决方案
   - 为后续优化提供参考

5. **迭代改进**
   - 不要期望一次完美
   - 持续测试、调整、优化

## 🚨 常见问题

### 问题1: 后端服务启动失败
**原因：** API Key未配置
**解决：** 检查环境变量 `DASHSCOPE_API_KEY`

### 问题2: Proofic WASM编译失败
**原因：** DSL语法错误
**解决：** 检查生成的DSL代码，对比示例

### 问题3: 生成的DSL使用小写变量名
**原因：** 变量映射未生效
**解决：** 检查 `variable_mapping.py` 的映射规则

### 问题4: 生成的DSL缺少必需元素
**原因：** 模板或Prompt有问题
**解决：** 检查模板定义和Prompt结构

### 问题5: LLM生成的DSL不符合语法
**原因：** Prompt不够清晰或Few-shot示例不够
**解决：** 优化Prompt，添加更多示例

## 📞 需要帮助？

如果遇到问题，可以：
1. 查看日志文件（backend/logs/）
2. 检查浏览器控制台
3. 查看Proofic WASM的错误信息
4. 参考DSL示例库
5. 重新阅读DSL规范文档

---

**准备好了吗？开始测试吧！** 🚀
