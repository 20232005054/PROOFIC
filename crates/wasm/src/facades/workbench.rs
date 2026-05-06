use tableout_core::{
    apply_authoring_mutation, apply_authoring_mutation_and_compile, compile_dsl,
    describe_plugin_capability, profile_dataset, ApplyAuthoringMutationCompileRequest,
    ApplyAuthoringMutationCompileResponse, ApplyAuthoringMutationRequest,
    ApplyAuthoringMutationResponse, CompileDslRequest, CompileDslResponse,
    PluginCapabilityDescriptor, ProfileDatasetCommand, ProfileDatasetResult,
};

// workbench facade 只暴露粗粒度工作流入口。
// DSL 解析、默认规则补全和统计决策必须下沉到 core，避免 wasm/web 侧复制业务逻辑。
pub fn inspect() -> &'static str {
    "workbench_inspect"
}

pub fn compile_and_normalize(request: &CompileDslRequest) -> CompileDslResponse {
    compile_dsl(request)
}

pub fn mutate_authoring(
    request: &ApplyAuthoringMutationRequest,
) -> Option<ApplyAuthoringMutationResponse> {
    apply_authoring_mutation(request)
}

pub fn mutate_authoring_and_compile(
    request: &ApplyAuthoringMutationCompileRequest,
) -> Option<ApplyAuthoringMutationCompileResponse> {
    apply_authoring_mutation_and_compile(request)
}

pub fn describe_method_capability(method_name: &str) -> PluginCapabilityDescriptor {
    describe_plugin_capability(method_name)
}

pub fn profile_imported_dataset(
    request: &ProfileDatasetCommand,
) -> Result<ProfileDatasetResult, String> {
    profile_dataset(request).map_err(|error| error.to_string())
}
