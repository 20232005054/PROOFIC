import { useMemo } from "react";

export interface AgentProgress {
  agent: string;
  status: "pending" | "running" | "completed" | "failed";
  message: string;
  timestamp?: number;
}

interface AgentMonitorProps {
  progress: AgentProgress[];
  error: string | null;
}

const AGENT_NAMES: Record<string, string> = {
  document_understanding: "📄 文档理解",
  semantic_mapping: "🔗 语义映射",
  dsl_generation: "⚙️ DSL生成",
  validation: "✅ 验证",
  wasm_validation: "🔬 WASM验证",
  optimization: "🚀 优化",
  review: "👁️ 审核",
};

const STATUS_ICONS: Record<AgentProgress["status"], string> = {
  pending: "⏳",
  running: "🔄",
  completed: "✅",
  failed: "❌",
};

export function AgentMonitor({ progress, error }: AgentMonitorProps) {
  const currentAgent = useMemo(() => {
    return progress.find((p) => p.status === "running")?.agent ?? null;
  }, [progress]);

  const completedCount = useMemo(() => {
    return progress.filter((p) => p.status === "completed").length;
  }, [progress]);

  const totalCount = progress.length;

  return (
    <div className="agent-monitor panel">
      <div className="pane-title">
        <strong>Agent执行进度</strong>
        <span>
          {completedCount} / {totalCount} 完成
        </span>
      </div>

      <div className="agent-monitor-content">
        {error && (
          <div className="agent-error-banner">
            <strong>❌ 执行失败</strong>
            <p>{error}</p>
          </div>
        )}

        <div className="agent-progress-list">
          {progress.map((item, index) => (
            <AgentProgressItem
              key={`${item.agent}-${index}`}
              progress={item}
              isActive={item.agent === currentAgent}
            />
          ))}
        </div>

        {totalCount > 0 && !error && (
          <div className="agent-progress-bar">
            <div
              className="agent-progress-fill"
              style={{ width: `${(completedCount / totalCount) * 100}%` }}
            />
          </div>
        )}
      </div>
    </div>
  );
}

function AgentProgressItem({
  progress,
  isActive,
}: {
  progress: AgentProgress;
  isActive: boolean;
}) {
  const agentName = AGENT_NAMES[progress.agent] ?? progress.agent;
  const statusIcon = STATUS_ICONS[progress.status];

  return (
    <div
      className={`agent-progress-item ${progress.status}${isActive ? " active" : ""}`}
    >
      <div className="agent-progress-header">
        <span className="agent-progress-icon">{statusIcon}</span>
        <strong>{agentName}</strong>
        {progress.timestamp && (
          <span className="agent-progress-time">
            {new Date(progress.timestamp).toLocaleTimeString()}
          </span>
        )}
      </div>
      <p className="agent-progress-message">{progress.message}</p>
    </div>
  );
}
