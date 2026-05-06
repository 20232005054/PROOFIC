import { buildProfileReviewPacket } from "./profile/profileEditing";
import { extractSampleRows } from "./csvPreview";
import {
  buildOverridesFromSuggestionText,
  buildPatchFromSuggestionText,
} from "./workbenchProfileActions";
import type {
  ProfileOverrides,
  RawDatasetRecord,
  StoredProfile,
} from "./types";

export type AiReviewPacketActionResult = {
  packetText: string;
  statusMessage: string;
};

export type AiSuggestionPreviewActionResult = {
  patchPreview: string;
  statusMessage: string;
};

export type AiSuggestionApplyActionResult = {
  patchPreview: string;
  nextOverrides: ProfileOverrides;
  statusMessage: string;
};

// AI 协作动作只负责组装 review packet / patch preview / next overrides，
// 真正的 overrides 落库仍由组件主线统一处理。
export function generateAiReviewPacketAction(
  profile: StoredProfile,
  rawDataset: RawDatasetRecord,
  aiGoal: string,
  aiFocusVariables: string,
): AiReviewPacketActionResult {
  const packet = buildProfileReviewPacket(
    profile,
    aiFocusVariables
      .split(",")
      .map((item) => item.trim())
      .filter(Boolean),
    extractSampleRows(rawDataset.csvText, 6),
    aiGoal.trim(),
  );

  return {
    packetText: JSON.stringify(packet, null, 2),
    statusMessage: "已生成 AI review packet。",
  };
}

export function previewAiSuggestionsAction(
  aiSuggestionText: string,
): AiSuggestionPreviewActionResult {
  return {
    patchPreview: buildPatchFromSuggestionText(aiSuggestionText).patchPreview,
    statusMessage: "已把 AI 建议整理成 override patch。",
  };
}

export function applyAiSuggestionsAction(
  profile: StoredProfile,
  aiSuggestionText: string,
): AiSuggestionApplyActionResult {
  const { patchPreview, nextOverrides } = buildOverridesFromSuggestionText(
    profile,
    aiSuggestionText,
  );

  return {
    patchPreview,
    nextOverrides,
    statusMessage: "AI 建议已进入 review/apply 主线。",
  };
}
