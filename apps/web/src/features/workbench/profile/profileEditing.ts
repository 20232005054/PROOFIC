import type {
  ProfileOverridePatch,
  ProfileOverrides,
  ProfileReviewPacket,
  ProfileSampleRow,
  ProfileSuggestionBatch,
  StoredProfile,
  VariableCatalogEntry,
  VariableSemanticHint,
} from "../types";

export function buildProfileReviewPacket(
  profile: StoredProfile,
  focusVariables: string[],
  sampleRows: ProfileSampleRow[],
  userGoal: string,
): ProfileReviewPacket {
  const requested = new Set(focusVariables);
  const variables = profile.resolved_profile.variable_catalog
    .filter((variable) => requested.size === 0 || requested.has(variable.name))
    .map((variable) => ({
      name: variable.name,
      label: variable.label,
      technical_type: variable.technical_type ?? null,
      analysis_type: variable.analysis_type ?? null,
      semantic_role: variable.semantic_role ?? null,
      semantic_hints:
        profile.resolved_profile.variable_semantic_hints[variable.name] ?? [],
    }));

  return {
    dataset_name: profile.dataset_name,
    profile_name: profile.profile_name,
    user_goal,
    dataset_summary: profile.resolved_profile.dataset_profile,
    dataset_semantic_summary: profile.resolved_profile.dataset_semantic_profile,
    focus_variables: variables,
    domain_focus: buildDomainFocus(profile, focusVariables),
    sample_rows: sampleRows,
    notices: profile.notices,
  };
}

export function suggestionsToPatch(
  suggestions: ProfileSuggestionBatch,
): ProfileOverridePatch {
  const patch: ProfileOverridePatch = {
    variable_overrides: {},
  };

  for (const suggestion of suggestions.dataset_changes ?? []) {
    patch.dataset_semantic_profile ??= {};

    if (suggestion.field === "population_variables") {
      patch.dataset_semantic_profile.population_variables = suggestion.values ?? null;
      continue;
    }

    if (suggestion.field === "grain") {
      patch.dataset_semantic_profile.grain = suggestion.value ?? null;
    }
    if (suggestion.field === "dataset_class") {
      patch.dataset_semantic_profile.dataset_class = suggestion.value ?? null;
    }
    if (suggestion.field === "subject_id_variable") {
      patch.dataset_semantic_profile.subject_id_variable = suggestion.value ?? null;
    }
    if (suggestion.field === "treatment_variable") {
      patch.dataset_semantic_profile.treatment_variable = suggestion.value ?? null;
    }
    if (suggestion.field === "visit_variable") {
      patch.dataset_semantic_profile.visit_variable = suggestion.value ?? null;
    }
  }

  for (const suggestion of suggestions.variable_changes ?? []) {
    const existing = patch.variable_overrides[suggestion.variable] ?? {};

    if (suggestion.field === "label") {
      existing.label = suggestion.value ?? null;
    }
    if (suggestion.field === "technical_type") {
      existing.technical_type = suggestion.value ?? null;
    }
    if (suggestion.field === "analysis_type") {
      existing.analysis_type = suggestion.value ?? null;
    }
    if (suggestion.field === "semantic_role") {
      existing.semantic_role = suggestion.value ?? null;
    }

    patch.variable_overrides[suggestion.variable] = existing;
  }

  return patch;
}

function buildDomainFocus(
  profile: StoredProfile,
  focusVariables: string[],
) {
  const targets = new Set<string>(focusVariables);
  const semantics = profile.resolved_profile.dataset_semantic_profile;

  if (semantics.treatment_variable) {
    targets.add(semantics.treatment_variable);
  }
  if (semantics.visit_variable) {
    targets.add(semantics.visit_variable);
  }
  for (const variableName of semantics.population_variables) {
    targets.add(variableName);
  }

  return Array.from(targets)
    .map((variable) => {
      const domain = profile.resolved_profile.variable_domains[variable];
      if (!domain) {
        return null;
      }

      return {
        variable,
        role: inferDomainRole(semantics, variable),
        domain,
        evidence: profile.resolved_profile.domain_evidence[variable] ?? {
          observed_levels: [],
          metadata_levels: [],
          notes: [],
          preferred_positive_value: null,
        },
      };
    })
    .filter((item): item is NonNullable<typeof item> => item !== null);
}

function inferDomainRole(
  semantics: StoredProfile["resolved_profile"]["dataset_semantic_profile"],
  variable: string,
): string {
  if (semantics.treatment_variable === variable) {
    return "treatment";
  }
  if (semantics.visit_variable === variable) {
    return "visit";
  }
  if (semantics.population_variables.includes(variable)) {
    return "population";
  }
  return "variable";
}

export function mergePatchIntoOverrides(
  current: ProfileOverrides,
  patch: ProfileOverridePatch,
): ProfileOverrides {
  const next: ProfileOverrides = {
    dataset_semantic_profile: current.dataset_semantic_profile
      ? { ...current.dataset_semantic_profile }
      : undefined,
    variable_overrides: { ...current.variable_overrides },
  };

  if (patch.dataset_semantic_profile) {
    next.dataset_semantic_profile = {
      ...(next.dataset_semantic_profile ?? {}),
      ...patch.dataset_semantic_profile,
    };
  }

  for (const [variableName, variablePatch] of Object.entries(
    patch.variable_overrides,
  )) {
    next.variable_overrides[variableName] = {
      ...(next.variable_overrides[variableName] ?? {}),
      ...variablePatch,
    };
  }

  return next;
}

// profile editor 当前只做 metadata 层的确定性合并，不承担统计计算。
export function applyOverridesToProfile(
  profile: StoredProfile,
  overrides: ProfileOverrides,
): StoredProfile {
  const resolvedDataset = {
    ...profile.inferred_profile.dataset_semantic_profile,
    ...(overrides.dataset_semantic_profile ?? {}),
  };

  const resolvedVariableCatalog = profile.inferred_profile.variable_catalog.map((variable) =>
    applyVariableOverride(variable, overrides.variable_overrides[variable.name]),
  );

  const resolvedHints = { ...profile.inferred_profile.variable_semantic_hints };

  for (const [variableName, variableOverride] of Object.entries(
    overrides.variable_overrides,
  )) {
    if (variableOverride.semantic_hints) {
      resolvedHints[variableName] = variableOverride.semantic_hints as VariableSemanticHint[];
    }
  }

  return {
    ...profile,
    overrides,
    resolved_profile: {
      ...profile.inferred_profile,
      dataset_semantic_profile: resolvedDataset,
      variable_catalog: resolvedVariableCatalog,
      variable_semantic_hints: resolvedHints,
    },
  };
}

function applyVariableOverride(
  variable: VariableCatalogEntry,
  override?: {
    label?: string | null;
    technical_type?: string | null;
    analysis_type?: string | null;
    semantic_role?: string | null;
  },
): VariableCatalogEntry {
  if (!override) {
    return variable;
  }

  return {
    ...variable,
    label: override.label ?? variable.label,
    technical_type: override.technical_type ?? variable.technical_type,
    analysis_type: override.analysis_type ?? variable.analysis_type,
    semantic_role: override.semantic_role ?? variable.semantic_role,
  };
}
