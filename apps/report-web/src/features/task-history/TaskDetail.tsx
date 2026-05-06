import { useState } from "react";

interface GenerationTask {
  task_id: string;
  user_id: string;
  status: "pending" | "running" | "completed" | "failed";
  created_at: number;
  updated_at: number;
  sap_text: string;
  result?: {
    dsl_code: string;
    pattern_id: string;
    pattern_name: string;
  };
  error?: string;
  agent_executions: AgentExecution[];
}

interface AgentExecution {
  agent: string;
  status: "pending" | "running" | "completed" | "failed";
  started_at?: number;
  completed_at?: number;
  result?: any;
  error?: string;
}

interface TaskDetailProps {
  task: GenerationTask;
  onBack: () => void;
  onDelete: (taskId: string) => void;
}

const AGENT_NAMES: Record<string, string> = {
  document_understanding: "📄 文档理解",
  semantic_mapping: "🔗 语义映射",
  dsl_generation: "⚙️ DSL生成",
  optimization: "🚀 优化",
  review: "👁️ 审核",
};

export function TaskDetail({ task, onBack, onDelete }: TaskDetailProps) {
  const [activeTab, setActiveTab] = useState<"overview" | "agents" | "result" | "feedback">(
    "overview"
  );
  const [feedback, setFeedback] = useState("");
  const [submittingFeedback, setSubmittingFeedback] = useState(false);

  function formatDate(timestamp: number) {
    return new Date(timestamp * 1000).toLocaleString("zh-CN");
  }

  function formatDuration(startTimestamp?: number, endTimestamp?: number) {
    if (!startTimestamp || !endTimestamp) {
      return "N/A";
    }
    const duration = endTimestamp - startTimestamp;
    return `${duration.toFixed(2)}s`;
  }

  function getStatusBadge(status: string) {
    const badges: Record<string, string> = {
      pending: "⏳ 等待中",
      running: "🔄 运行中",
      completed: "✅ 已完成",
      failed: "❌ 失败",
    };
    return badges[status] ?? status;
  }

  async function handleSubmitFeedback() {
    if (!feedback.trim()) {
      alert("请输入反馈内容");
      return;
    }

    setSubmittingFeedback(true);

    try {
      // TODO: 实现反馈提交API
      await new Promise((resolve) => setTimeout(resolve, 1000));
      alert("反馈已提交！");
      setFeedback("");
    } catch (err) {
      alert("提交失败，请重试");
    } finally {
      setSubmittingFeedback(false);
    }
  }

  async function handleRegenerate() {
    if (!confirm("确定要重新生成吗？")) {
      return;
    }

    try {
      // TODO: 实现重新生成API
      alert("重新生成功能开发中...");
    } catch (err) {
      alert("重新生成失败");
    }
  }

  function copyToClipboard(text: string) {
    navigator.clipboard.writeText(text);
    alert("已复制到剪贴板");
  }

  return (
    <main className="shell">
      <header className="topbar topbar-with-actions">
        <button onClick={onBack} className="back-button">
          ← 返回
        </button>
        <strong>任务详情 - {task.task_id.slice(0, 8)}</strong>
        <nav className="topbar-actions" aria-label="Primary">
          <button onClick={() => onDelete(task.task_id)} className="danger-button">
            删除任务
          </button>
        </nav>
      </header>

      <div className="page-container">
        <div className="task-detail-header">
          <div className="task-detail-title">
            <h1>任务 {task.task_id}</h1>
            <span className={`status-badge status-${task.status}`}>
              {getStatusBadge(task.status)}
            </span>
          </div>
          <div className="task-detail-meta">
            <div className="meta-item">
              <strong>创建时间:</strong> {formatDate(task.created_at)}
            </div>
            <div className="meta-item">
              <strong>更新时间:</strong> {formatDate(task.updated_at)}
            </div>
            <div className="meta-item">
              <strong>用户ID:</strong> {task.user_id}
            </div>
          </div>
        </div>

        <div className="tabs">
          <button
            className={`tab ${activeTab === "overview" ? "active" : ""}`}
            onClick={() => setActiveTab("overview")}
          >
            概览
          </button>
          <button
            className={`tab ${activeTab === "agents" ? "active" : ""}`}
            onClick={() => setActiveTab("agents")}
          >
            Agent执行
          </button>
          {task.result && (
            <button
              className={`tab ${activeTab === "result" ? "active" : ""}`}
              onClick={() => setActiveTab("result")}
            >
              生成结果
            </button>
          )}
          <button
            className={`tab ${activeTab === "feedback" ? "active" : ""}`}
            onClick={() => setActiveTab("feedback")}
          >
            人工反馈
          </button>
        </div>

        <div className="tab-content">
          {activeTab === "overview" && (
            <div className="overview-tab">
              <section className="detail-section">
                <h2>SAP文本</h2>
                <pre className="code-block">{task.sap_text}</pre>
                <button
                  onClick={() => copyToClipboard(task.sap_text)}
                  className="secondary-button"
                >
                  📋 复制
                </button>
              </section>

              {task.error && (
                <section className="detail-section">
                  <h2>错误信息</h2>
                  <div className="error-banner">
                    <p>{task.error}</p>
                  </div>
                </section>
              )}

              <section className="detail-section">
                <h2>执行统计</h2>
                <div className="stats-grid">
                  <div className="stat-card">
                    <div className="stat-value">{task.agent_executions.length}</div>
                    <div className="stat-label">总Agent数</div>
                  </div>
                  <div className="stat-card">
                    <div className="stat-value">
                      {task.agent_executions.filter((e) => e.status === "completed").length}
                    </div>
                    <div className="stat-label">已完成</div>
                  </div>
                  <div className="stat-card">
                    <div className="stat-value">
                      {task.agent_executions.filter((e) => e.status === "failed").length}
                    </div>
                    <div className="stat-label">失败</div>
                  </div>
                </div>
              </section>
            </div>
          )}

          {activeTab === "agents" && (
            <div className="agents-tab">
              <section className="detail-section">
                <h2>Agent执行详情</h2>
                <div className="agent-execution-list">
                  {task.agent_executions.map((execution, index) => (
                    <div key={index} className="agent-execution-card">
                      <div className="agent-execution-header">
                        <strong>{AGENT_NAMES[execution.agent] ?? execution.agent}</strong>
                        <span className={`status-badge status-${execution.status}`}>
                          {getStatusBadge(execution.status)}
                        </span>
                      </div>

                      <div className="agent-execution-meta">
                        {execution.started_at && (
                          <span>开始: {formatDate(execution.started_at)}</span>
                        )}
                        {execution.completed_at && (
                          <span>完成: {formatDate(execution.completed_at)}</span>
                        )}
                        {execution.started_at && execution.completed_at && (
                          <span>
                            耗时: {formatDuration(execution.started_at, execution.completed_at)}
                          </span>
                        )}
                      </div>

                      {execution.error && (
                        <div className="agent-execution-error">
                          <strong>错误:</strong> {execution.error}
                        </div>
                      )}

                      {execution.result && (
                        <details className="agent-execution-result">
                          <summary>查看结果</summary>
                          <pre className="code-block">
                            {JSON.stringify(execution.result, null, 2)}
                          </pre>
                        </details>
                      )}
                    </div>
                  ))}
                </div>
              </section>
            </div>
          )}

          {activeTab === "result" && task.result && (
            <div className="result-tab">
              <section className="detail-section">
                <h2>生成结果</h2>
                <div className="result-info">
                  <div className="info-item">
                    <strong>Pattern ID:</strong> {task.result.pattern_id}
                  </div>
                  <div className="info-item">
                    <strong>Pattern名称:</strong> {task.result.pattern_name}
                  </div>
                </div>
              </section>

              <section className="detail-section">
                <h2>DSL代码</h2>
                <pre className="code-block">{task.result.dsl_code}</pre>
                <button
                  onClick={() => copyToClipboard(task.result!.dsl_code)}
                  className="secondary-button"
                >
                  📋 复制代码
                </button>
              </section>
            </div>
          )}

          {activeTab === "feedback" && (
            <div className="feedback-tab">
              <section className="detail-section">
                <h2>人工反馈</h2>
                <p className="section-description">
                  如果生成结果不符合预期，您可以提供反馈或重新生成。
                </p>

                <div className="feedback-form">
                  <label>
                    <strong>反馈内容:</strong>
                    <textarea
                      value={feedback}
                      onChange={(e) => setFeedback(e.target.value)}
                      placeholder="请描述问题或改进建议..."
                      rows={6}
                      className="feedback-textarea"
                    />
                  </label>

                  <div className="feedback-actions">
                    <button
                      onClick={handleSubmitFeedback}
                      disabled={submittingFeedback || !feedback.trim()}
                      className="primary-button"
                    >
                      {submittingFeedback ? "提交中..." : "提交反馈"}
                    </button>
                    <button onClick={handleRegenerate} className="secondary-button">
                      🔄 重新生成
                    </button>
                  </div>
                </div>
              </section>
            </div>
          )}
        </div>
      </div>
    </main>
  );
}
