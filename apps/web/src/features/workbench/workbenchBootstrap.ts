import { createAdslMockDemo } from "../dataset/demo/adslMock";
import type {
  BootstrapStage,
  ProfilePayload,
  RawDatasetRecord,
  StoredProfile,
} from "./types";

export const demoDataset = createAdslMockDemo();

function normalizeProfilePayload(
  payload: ProfilePayload | null | undefined,
  datasetName: string,
): ProfilePayload {
  const datasetProfile = payload?.dataset_profile;
  const datasetSemanticProfile = payload?.dataset_semantic_profile;

  return {
    dataset_profile: {
      dataset_name: datasetProfile?.dataset_name ?? datasetName,
      row_count: datasetProfile?.row_count ?? 0,
      column_count: datasetProfile?.column_count ?? 0,
      missing_cell_count: datasetProfile?.missing_cell_count ?? 0,
      key_candidates: datasetProfile?.key_candidates ?? [],
      dataset_class_guess: datasetProfile?.dataset_class_guess ?? null,
    },
    variable_catalog: payload?.variable_catalog ?? [],
    dataset_semantic_profile: {
      dataset_name: datasetSemanticProfile?.dataset_name ?? datasetName,
      grain: datasetSemanticProfile?.grain ?? "record",
      dataset_class: datasetSemanticProfile?.dataset_class ?? null,
      subject_id_variable: datasetSemanticProfile?.subject_id_variable ?? null,
      treatment_variable: datasetSemanticProfile?.treatment_variable ?? null,
      visit_variable: datasetSemanticProfile?.visit_variable ?? null,
      population_variables: datasetSemanticProfile?.population_variables ?? [],
    },
    variable_semantic_hints: payload?.variable_semantic_hints ?? {},
    variable_previews: payload?.variable_previews ?? {},
    // 兼容 indexedDB 中缺少值域切片的旧版 profile，避免首屏 compile 在这里直接崩溃。
    variable_domains: payload?.variable_domains ?? {},
    domain_evidence: payload?.domain_evidence ?? {},
  };
}

export function normalizeStoredProfile(candidate: StoredProfile): StoredProfile {
  const datasetName = candidate.dataset_name ?? candidate.profile_name;

  return {
    ...candidate,
    notices: candidate.notices ?? [],
    overrides: {
      dataset_semantic_profile: candidate.overrides?.dataset_semantic_profile ?? null,
      variable_overrides: candidate.overrides?.variable_overrides ?? {},
    },
    inferred_profile: normalizeProfilePayload(candidate.inferred_profile, datasetName),
    resolved_profile: normalizeProfilePayload(candidate.resolved_profile, datasetName),
  };
}

export function buildDemoRawDataset(): RawDatasetRecord {
  const datasetId = demoDataset.datasetName;
  const datasetContextId = `${datasetId}::v1`;

  return {
    datasetContextId,
    datasetId,
    datasetName: demoDataset.datasetName,
    versionNumber: 1,
    rawDataRef: `indexeddb://raw_datasets/${datasetContextId}.raw`,
    profileName: `${datasetContextId}.profile`,
    fileName: "adsl.csv",
    csvText: demoDataset.csv,
    importedAt: new Date().toISOString(),
  };
}

export function isStoredProfileReady(candidate: StoredProfile | null | undefined) {
  // 兼容 indexedDB 中可能残留的旧版 profile；关键切片不完整时首屏自动重建。
  // 这里只看 variable_catalog / previews 还不够，因为旧缓存可能缺 formal domain：
  // final preview 会回退到 observed levels，但 shell preview 需要 variable_domains 才能展开下级 level。
  if (
    !candidate?.resolved_profile?.variable_catalog?.length ||
    !candidate?.resolved_profile?.dataset_semantic_profile ||
    !candidate?.resolved_profile?.variable_previews
  ) {
    return false;
  }

  return hasCompleteVariableCatalog(candidate) && hasRequiredVariableDomains(candidate);
}

function hasCompleteVariableCatalog(candidate: StoredProfile): boolean {
  const columnCount = candidate.resolved_profile.dataset_profile.column_count ?? 0;
  const catalogCount = candidate.resolved_profile.variable_catalog.length;

  // 旧缓存可能留下“dataset_profile 仍是完整列数，但 variable_catalog 被旧逻辑裁短”的 profile。
  // Summary Authoring 现在直接依赖 resolved_profile.variable_catalog 做全量候选，
  // 因此这里必须把 catalog 缺列视为 stale profile，首屏自动 reprofile。
  return columnCount <= 0 || catalogCount === columnCount;
}

function hasRequiredVariableDomains(candidate: StoredProfile): boolean {
  const variableDomains = candidate.resolved_profile.variable_domains ?? {};

  return candidate.resolved_profile.variable_catalog
    .filter((variable) =>
      ["Categorical", "Binary", "Ordinal", "FlagLike"].includes(
        variable.analysis_type ?? "",
      ),
    )
    .every((variable) => (variableDomains[variable.name]?.levels?.length ?? 0) > 0);
}

export function bootstrapStageMessage(stage: BootstrapStage) {
  switch (stage) {
    case "reading_raw":
      return "首屏启动：正在读取 raw data...";
    case "checking_profile":
      return "首屏启动：正在检查 stored profile...";
    case "reprofiling":
      return "首屏启动：正在自动重新 Profile...";
    case "hydrating":
      return "首屏启动：正在装载 profile 选择状态...";
    case "compiling":
      return "首屏启动：正在编译 DSL 并生成 HTML...";
    case "ready":
      return "首屏启动完成。";
    case "error":
      return "首屏启动失败。";
    case "idle":
    default:
      return "正在准备 demo 数据与 profile...";
  }
}

export function bootstrapStageToLabel(stage: BootstrapStage) {
  switch (stage) {
    case "reading_raw":
      return "读取 Raw Data";
    case "checking_profile":
      return "检查 Stored Profile";
    case "reprofiling":
      return "自动重新 Profile";
    case "hydrating":
      return "装载 Profile 状态";
    case "compiling":
      return "编译 DSL / Render HTML";
    case "ready":
      return "Ready";
    case "error":
      return "Bootstrap Error";
    case "idle":
    default:
      return "Idle";
  }
}
