import {
  applyOverridesToProfile,
  mergePatchIntoOverrides,
  suggestionsToPatch,
} from "./profile/profileEditing";
import type {
  ProfileOverridePatch,
  ProfileOverrides,
  ProfileSuggestionBatch,
  StoredProfile,
} from "./types";

type DatasetSemanticOverrideField =
  | "subject_id_variable"
  | "treatment_variable"
  | "visit_variable"
  | "grain";

type VariableOverrideField = "label" | "analysis_type" | "semantic_role";

// 这个模块只负责 profile override 的确定性事件编排，
// 不承担统计计算，也不直接驱动 HTML 结果重算。
export function buildDatasetOverride(
  profile: StoredProfile,
  field: DatasetSemanticOverrideField,
  value: string,
): ProfileOverrides {
  return {
    dataset_semantic_profile: {
      ...(profile.overrides.dataset_semantic_profile ?? {}),
      [field]: value.trim() || null,
    },
    variable_overrides: { ...profile.overrides.variable_overrides },
  };
}

export function buildPopulationVariablesOverride(
  profile: StoredProfile,
  value: string,
): ProfileOverrides {
  return {
    dataset_semantic_profile: {
      ...(profile.overrides.dataset_semantic_profile ?? {}),
      population_variables: value
        .split(",")
        .map((item) => item.trim())
        .filter(Boolean),
    },
    variable_overrides: { ...profile.overrides.variable_overrides },
  };
}

export function buildVariableOverride(
  profile: StoredProfile,
  variableName: string,
  field: VariableOverrideField,
  value: string,
): ProfileOverrides {
  return {
    dataset_semantic_profile: profile.overrides.dataset_semantic_profile
      ? { ...profile.overrides.dataset_semantic_profile }
      : undefined,
    variable_overrides: {
      ...profile.overrides.variable_overrides,
      [variableName]: {
        ...(profile.overrides.variable_overrides[variableName] ?? {}),
        [field]: value.trim() || null,
      },
    },
  };
}

export function applyProfileOverrides(
  profile: StoredProfile,
  nextOverrides: ProfileOverrides,
): StoredProfile {
  return applyOverridesToProfile(profile, nextOverrides);
}

export function buildPatchFromSuggestionText(
  suggestionText: string,
): { patch: ProfileOverridePatch; patchPreview: string } {
  const patch = suggestionsToPatch(JSON.parse(suggestionText) as ProfileSuggestionBatch);
  return {
    patch,
    patchPreview: JSON.stringify(patch, null, 2),
  };
}

export function buildOverridesFromSuggestionText(
  profile: StoredProfile,
  suggestionText: string,
): { patch: ProfileOverridePatch; patchPreview: string; nextOverrides: ProfileOverrides } {
  const { patch, patchPreview } = buildPatchFromSuggestionText(suggestionText);

  return {
    patch,
    patchPreview,
    nextOverrides: mergePatchIntoOverrides(profile.overrides, patch),
  };
}
