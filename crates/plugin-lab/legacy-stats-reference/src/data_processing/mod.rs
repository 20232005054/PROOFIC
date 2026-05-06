mod append_datasets;
mod fill_missing;
mod filter_rows;
mod join_datasets;
mod rename_columns;
mod sample_rows;
mod types;
mod utils;

use serde_json::json;

pub use append_datasets::process_append_datasets_impl;
pub use fill_missing::process_fill_missing_impl;
pub use filter_rows::process_filter_rows_impl;
pub use join_datasets::process_join_datasets_impl;
pub use rename_columns::process_rename_columns_impl;
pub use sample_rows::process_sample_rows_impl;
pub use types::*;

pub fn execute_processing_impl(
    columns: Vec<ColumnData>,
    request: ProcessingRequest,
) -> Result<ProcessingResult, String> {
    let operation = request.operation.trim().to_lowercase();
    let params = if request.params.is_null() {
        json!({})
    } else {
        request.params
    };

    match operation.as_str() {
        "fill_missing" => {
            let config: FillMissingConfig = serde_json::from_value(params)
                .map_err(|e| format!("fill_missing: invalid params: {e}"))?;
            process_fill_missing_impl(columns, config)
        }
        "rename_columns" => {
            let config: RenameColumnsConfig = serde_json::from_value(params)
                .map_err(|e| format!("rename_columns: invalid params: {e}"))?;
            process_rename_columns_impl(columns, config)
        }
        "filter_rows" => {
            let config: FilterRowsConfig = serde_json::from_value(params)
                .map_err(|e| format!("filter_rows: invalid params: {e}"))?;
            process_filter_rows_impl(columns, config)
        }
        "sample_rows" => {
            let config: SampleRowsConfig = serde_json::from_value(params)
                .map_err(|e| format!("sample_rows: invalid params: {e}"))?;
            process_sample_rows_impl(columns, config)
        }
        "" => Err("processing operation is required".to_string()),
        other => Err(format!("unsupported processing operation: {other}")),
    }
}

pub fn execute_pair_processing_impl(
    left_columns: Vec<ColumnData>,
    right_columns: Vec<ColumnData>,
    request: ProcessingRequest,
) -> Result<ProcessingResult, String> {
    let operation = request.operation.trim().to_lowercase();
    let params = if request.params.is_null() {
        json!({})
    } else {
        request.params
    };

    match operation.as_str() {
        "append_datasets" => {
            let config: AppendDatasetsConfig = serde_json::from_value(params)
                .map_err(|e| format!("append_datasets: invalid params: {e}"))?;
            process_append_datasets_impl(left_columns, right_columns, config)
        }
        "join_datasets" => {
            let config: JoinDatasetsConfig = serde_json::from_value(params)
                .map_err(|e| format!("join_datasets: invalid params: {e}"))?;
            process_join_datasets_impl(left_columns, right_columns, config)
        }
        "" => Err("processing operation is required".to_string()),
        other => Err(format!("unsupported pair processing operation: {other}")),
    }
}
