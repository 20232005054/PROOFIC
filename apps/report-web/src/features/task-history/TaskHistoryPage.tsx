import { useEffect, useState } from "react";
import { TaskDetail } from "./TaskDetail";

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

interface TaskListResponse {
  total: number;
  tasks: GenerationTask[];
}

export function TaskHistoryPage() {
  const [tasks, setTasks] = useState<GenerationTask[]>([]);
  const [selectedTask, setSelectedTask] = useState<GenerationTask | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [statusFilter, setStatusFilter] = useState<string>("all");
  const [stats, setStats] = useState<any>(null);

  useEffect(() => {
    loadTasks();
    loadStats();
  }, [statusFilter]);

  async function loadTasks() {
    setLoading(true);
    setError(null);

    try {
      const params = new URLSearchParams();
      if (statusFilter !== "all") {
        params.append("status", statusFilter);
      }
      params.append("limit", "50");

      const response = await fetch(`http://localhost:8000/api/tasks?${params}`);
      if (!response.ok) {
        throw new Error(`HTTP ${response.status}: ${response.statusText}`);
      }

      const data: TaskListResponse = await response.json();
      setTasks(data.tasks);
    } catch (err) {
      const message = err instanceof Error ? err.message : String(err);
      setError(message);
    } finally {
      setLoading(false);
    }
  }

  async function loadStats() {
    try {
      const response = await fetch("http://localhost:8000/api/tasks/stats/summary");
      if (response.ok) {
        const data = await response.json();
        setStats(data);
      }
    } catch (err) {
      console.error("Failed to load stats:", err);
    }
  }

  async function deleteTask(taskId: string) {
    if (!confirm("确定要删除这个任务吗？")) {
      return;
    }

    try {
      const response = await fetch(`http://localhost:8000/api/tasks/${taskId}`, {
        method: "DELETE",
      });

      if (!response.ok) {
        throw new Error(`HTTP ${response.status}: ${response.statusText}`);
      }

      // 刷新列表
      await loadTasks();
      await loadStats();

      // 如果删除的是当前选中的任务，清除选中
      if (selectedTask?.task_id === taskId) {
        setSelectedTask(null);
      }
    } catch (err) {
      const message = err instanceof Error ? err.message : String(err);
      alert(`删除失败: ${message}`);
    }
  }

  function formatDate(timestamp: number) {
    return new Date(timestamp * 1000).toLocaleString("zh-CN");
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

  if (selectedTask) {
    return (
      <TaskDetail
        task={selectedTask}
        onBack={() => setSelectedTask(null)}
        onDelete={deleteTask}
      />
    );
  }

  return (
    <main className="shell">
      <header className="topbar topbar-with-actions">
        <strong>任务历史</strong>
        <nav className="topbar-actions" aria-label="Primary">
          <a className="secondary-button topbar-link" href="/" target="_blank" rel="noreferrer">
            Workbench
          </a>
          <a className="secondary-button topbar-link" href="/generate" target="_blank" rel="noreferrer">
            Agent生成
          </a>
          <a className="secondary-button topbar-link" href="/patterns" target="_blank" rel="noreferrer">
            Patterns
          </a>
        </nav>
      </header>

      <div className="page-container">
        <div className="page-header">
          <h1>任务历史</h1>
          <p className="page-description">查看所有DSL生成任务的历史记录</p>
        </div>

        {stats && (
          <div className="stats-grid">
            <div className="stat-card">
              <div className="stat-value">{stats.total}</div>
              <div className="stat-label">总任务数</div>
            </div>
            <div className="stat-card">
              <div className="stat-value">{stats.by_status.completed}</div>
              <div className="stat-label">已完成</div>
            </div>
            <div className="stat-card">
              <div className="stat-value">{stats.by_status.running}</div>
              <div className="stat-label">运行中</div>
            </div>
            <div className="stat-card">
              <div className="stat-value">{stats.by_status.failed}</div>
              <div className="stat-label">失败</div>
            </div>
          </div>
        )}

        <div className="filter-bar">
          <label>
            状态过滤:
            <select
              value={statusFilter}
              onChange={(e) => setStatusFilter(e.target.value)}
              className="filter-select"
            >
              <option value="all">全部</option>
              <option value="pending">等待中</option>
              <option value="running">运行中</option>
              <option value="completed">已完成</option>
              <option value="failed">失败</option>
            </select>
          </label>
          <button onClick={loadTasks} className="secondary-button">
            🔄 刷新
          </button>
        </div>

        {loading && (
          <div className="loading-state">
            <div className="spinner" />
            <p>加载中...</p>
          </div>
        )}

        {error && (
          <div className="error-banner">
            <strong>❌ 加载失败</strong>
            <p>{error}</p>
            <button onClick={loadTasks} className="secondary-button">
              重试
            </button>
          </div>
        )}

        {!loading && !error && tasks.length === 0 && (
          <div className="empty-state">
            <p>📭 暂无任务记录</p>
            <a href="/generate" className="primary-button">
              创建新任务
            </a>
          </div>
        )}

        {!loading && !error && tasks.length > 0 && (
          <div className="task-list">
            {tasks.map((task) => (
              <div key={task.task_id} className="task-card">
                <div className="task-card-header">
                  <div className="task-card-title">
                    <strong>任务 {task.task_id.slice(0, 8)}</strong>
                    <span className={`status-badge status-${task.status}`}>
                      {getStatusBadge(task.status)}
                    </span>
                  </div>
                  <div className="task-card-actions">
                    <button
                      onClick={() => setSelectedTask(task)}
                      className="secondary-button"
                    >
                      查看详情
                    </button>
                    <button
                      onClick={() => deleteTask(task.task_id)}
                      className="danger-button"
                    >
                      删除
                    </button>
                  </div>
                </div>

                <div className="task-card-meta">
                  <span>创建时间: {formatDate(task.created_at)}</span>
                  <span>更新时间: {formatDate(task.updated_at)}</span>
                  <span>
                    Agent执行: {task.agent_executions.filter((e) => e.status === "completed").length} /{" "}
                    {task.agent_executions.length}
                  </span>
                </div>

                {task.result && (
                  <div className="task-card-result">
                    <strong>Pattern:</strong> {task.result.pattern_name}
                  </div>
                )}

                {task.error && (
                  <div className="task-card-error">
                    <strong>错误:</strong> {task.error}
                  </div>
                )}
              </div>
            ))}
          </div>
        )}
      </div>
    </main>
  );
}
