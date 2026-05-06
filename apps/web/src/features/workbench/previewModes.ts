import type { PreviewMode } from "./types";

// preview mode 的文案与选项集中放在这里，避免 toolbar/panel 各自维护一份枚举。
export const previewModeOptions: Array<{
  value: PreviewMode;
  label: string;
  description: string;
}> = [
  {
    value: "shell",
    label: "Shell",
    description: "只看结构壳，不等待真实统计值。",
  },
  {
    value: "final",
    label: "Final",
    description: "显示当前数据集实际计算结果。",
  },
];

export function describePreviewMode(mode: PreviewMode): string {
  return (
    previewModeOptions.find((option) => option.value === mode)?.description ??
    "未知 preview 模式。"
  );
}
