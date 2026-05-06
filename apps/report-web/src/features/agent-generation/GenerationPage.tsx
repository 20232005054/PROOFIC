import { useState } from "react";
import { SAPUploader } from "./SAPUploader";
import { AgentMonitor, type AgentProgress } from "./AgentMonitor";
import { useWebSocket } from "../../hooks/useWebSocket";
import { loadReportEngine } from "../../features/wasm-loader/engines/reportEngine";

export function GenerationPage() {
  const [dslCode, setDslCode] = useState<string | null>(null);
  const [progress, setProgress] = useState<AgentProgress[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [isGenerating, setIsGenerating] = useState(false);
  const [wasmValidation, setWasmValidation] = useState<{
    valid: boolean;
    diagnostics: any[];
  } | null>(null);

  const { sendMessage, isConnected } = useWebSocket({
    url: "ws://localhost:8000/api/ws/generate",
    onMessage: handleWebSocketMessage,
    onError: handleWebSocketError,
  });

  function handleWebSocketMessage(data: any) {
    const messageType = data.type;

    if (messageType === "progress") {
      const agentData = data.data;
      setProgress((prev) => {
        const existing = prev.find((p) => p.agent === agentData.agent);
        if (existing) {
          return prev.map((p) =>
            p.agent === agentData.agent
              ? {
                  agent: agentData.agent,
                  status: agentData.status,
                  message: agentData.message,
                  timestamp: Date.now(),
                }
              : p
          );
        }
        return [
          ...prev,
          {
            agent: agentData.agent,
            status: agentData.status,
            message: agentData.message,
            timestamp: Date.now(),
          },
        ];
      });
    } else if (messageType === "completed") {
      const generatedDsl = data.data.dsl_code;
      setDslCode(generatedDsl);
      setIsGenerating(false);
      setProgress((prev) =>
        prev.map((p) =>
          p.status === "running" ? { ...p, status: "completed" } : p
        )
      );
      
      // 使用WASM验证DSL
      void validateDslWithWasm(generatedDsl);
    } else if (messageType === "error") {
      setError(data.data.message);
      setIsGenerating(false);
      setProgress((prev) =>
        prev.map((p) =>
          p.status === "running" ? { ...p, status: "failed" } : p
        )
      );
    }
  }

  async function validateDslWithWasm(dslCode: string) {
    try {
      const engine = await loadReportEngine();
      const request = {
        source: dslCode,
        dataset_profiles: [],
      };
      const responseJson = engine.compile_report_json(JSON.stringify(request));
      const response = JSON.parse(responseJson);
      
      setWasmValidation({
        valid: response.diagnostics.length === 0,
        diagnostics: response.diagnostics,
      });
      
      // 添加WASM验证进度
      setProgress((prev) => [
        ...prev,
        {
          agent: "wasm_validation",
          status: response.diagnostics.length === 0 ? "completed" : "failed",
          message: response.diagnostics.length === 0 
            ? "✅ WASM验证通过" 
            : `⚠️ 发现${response.diagnostics.length}个问题`,
          timestamp: Date.now(),
        },
      ]);
    } catch (err) {
      console.error("WASM验证失败:", err);
      setWasmValidation({
        valid: false,
        diagnostics: [{ message: String(err) }],
      });
    }
  }

  function handleWebSocketError(error: string) {
    setError(`WebSocket错误: ${error}`);
    setIsGenerating(false);
  }

  function handleUpload(sapText: string) {
    setDslCode(null);
    setProgress([]);
    setError(null);
    setWasmValidation(null);
    setIsGenerating(true);

    sendMessage({
      sap_text: sapText,
      user_id: "user_001",
    });
  }

  function copyDslCode() {
    if (!dslCode) {
      return;
    }
    navigator.clipboard.writeText(dslCode);
    alert("DSL代码已复制到剪贴板");
  }

  function downloadDslCode() {
    if (!dslCode) {
      return;
    }
    const blob = new Blob([dslCode], { type: "text/plain;charset=utf-8" });
    const link = document.createElement("a");
    link.href = URL.createObjectURL(blob);
    link.download = "generated.tdsl";
    link.click();
    URL.revokeObjectURL(link.href);
  }

  return (
    <main className="shell generation-shell">
      <header className="topbar topbar-with-actions">
        <strong>Proofic Agent</strong>
        <nav className="topbar-actions" aria-label="Primary">
          <a className="secondary-button topbar-link" href="/">
            Workbench
          </a>
          <a className="secondary-button topbar-link" href="/patterns">
            Patterns
          </a>
          <a className="secondary-button topbar-link" href="/tasks">
            任务历史
          </a>
          <a className="secondary-button topbar-link" href="/datasets">
            Datasets
          </a>
        </nav>
      </header>

      <section className="generation-page">
        <header className="generation-heading">
          <div>
            <h1>DSL智能生成</h1>
            <p className="muted">
              上传SAP文档，AI Agent自动生成并验证DSL代码
            </p>
          </div>
          <div className="generation-status">
            <span className={`status-indicator ${isConnected ? "connected" : "disconnected"}`}>
              {isConnected ? "🟢 已连接" : "🔴 未连接"}
            </span>
          </div>
        </header>

        <div className="generation-layout">
          <div className="generation-input-column">
            <SAPUploader onUpload={handleUpload} disabled={isGenerating} />
            <AgentMonitor progress={progress} error={error} />
          </div>

          <div className="generation-output-column panel">
            <div className="pane-title">
              <strong>生成的DSL代码</strong>
              {dslCode && (
                <div className="dsl-output-actions">
                  {wasmValidation && (
                    <span className={`validation-badge ${wasmValidation.valid ? "valid" : "invalid"}`}>
                      {wasmValidation.valid ? "✅ 验证通过" : `⚠️ ${wasmValidation.diagnostics.length}个问题`}
                    </span>
                  )}
                  <button
                    className="secondary-button"
                    type="button"
                    onClick={copyDslCode}
                  >
                    复制
                  </button>
                  <button
                    className="secondary-button"
                    type="button"
                    onClick={downloadDslCode}
                  >
                    下载
                  </button>
                </div>
              )}
            </div>

            <div className="dsl-output-content">
              {dslCode ? (
                <>
                  <pre className="dsl-code-block">
                    <code>{dslCode}</code>
                  </pre>
                  {wasmValidation && wasmValidation.diagnostics.length > 0 && (
                    <div className="dsl-diagnostics">
                      <strong>诊断信息：</strong>
                      {wasmValidation.diagnostics.map((diag, idx) => (
                        <div key={idx} className="diagnostic-item">
                          {diag.message}
                        </div>
                      ))}
                    </div>
                  )}
                </>
              ) : (
                <div className="dsl-output-placeholder">
                  <p className="muted">
                    {isGenerating
                      ? "⏳ 正在生成DSL代码..."
                      : "等待上传SAP文档"}
                  </p>
                </div>
              )}
            </div>
          </div>
        </div>
      </section>
    </main>
  );
}
