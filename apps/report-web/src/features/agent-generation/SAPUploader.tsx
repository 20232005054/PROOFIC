import { useState } from "react";

interface SAPUploaderProps {
  onUpload: (sapText: string) => void;
  disabled?: boolean;
}

export function SAPUploader({ onUpload, disabled = false }: SAPUploaderProps) {
  const [sapText, setSapText] = useState("");
  const [fileName, setFileName] = useState<string | null>(null);

  async function handleFileChange(file: File | null) {
    if (!file) {
      return;
    }

    try {
      const text = await file.text();
      setSapText(text);
      setFileName(file.name);
    } catch (error) {
      const message = error instanceof Error ? error.message : String(error);
      alert(`文件读取失败: ${message}`);
    }
  }

  function handleSubmit() {
    if (!sapText.trim()) {
      alert("请先上传或输入SAP文本");
      return;
    }
    onUpload(sapText);
  }

  function clearInput() {
    setSapText("");
    setFileName(null);
  }

  return (
    <div className="sap-uploader panel">
      <div className="pane-title">
        <strong>SAP文档上传</strong>
        <span>上传或粘贴SAP文本</span>
      </div>

      <div className="sap-uploader-content">
        <div className="sap-uploader-actions">
          <label className="secondary-button">
            选择文件
            <input
              accept=".txt,.doc,.docx,.pdf"
              type="file"
              disabled={disabled}
              onChange={(event) => {
                void handleFileChange(event.currentTarget.files?.[0] ?? null);
                event.currentTarget.value = "";
              }}
            />
          </label>
          {fileName && (
            <span className="sap-file-name">
              📄 {fileName}
            </span>
          )}
          {sapText && (
            <button
              className="secondary-button"
              type="button"
              disabled={disabled}
              onClick={clearInput}
            >
              清除
            </button>
          )}
        </div>

        <textarea
          className="sap-text-input"
          placeholder="或直接粘贴SAP文本内容..."
          value={sapText}
          disabled={disabled}
          onChange={(e) => setSapText(e.target.value)}
          rows={12}
        />

        <div className="sap-uploader-footer">
          <span className="muted">
            {sapText ? `${sapText.length} 字符` : "等待输入"}
          </span>
          <button
            className="primary-button"
            type="button"
            disabled={disabled || !sapText.trim()}
            onClick={handleSubmit}
          >
            开始生成DSL
          </button>
        </div>
      </div>
    </div>
  );
}
