#![allow(dead_code)]

pub mod inference;
pub mod lmm;
pub mod mmrm;
pub mod optimizer;
pub mod output;
pub mod preprocess;
pub mod types;

pub use types::{ColumnData, CovarianceType, LmmConfig, MmrmConfig, ModelResult};

pub fn fit_lmm_impl(columns: Vec<ColumnData>, config: LmmConfig) -> Result<ModelResult, String> {
    let prepared = preprocess::prepare_lmm_data(&columns, &config)?;
    lmm::fit_lmm(prepared, &config)
}

pub fn fit_mmrm_impl(columns: Vec<ColumnData>, config: MmrmConfig) -> Result<ModelResult, String> {
    let prepared = preprocess::prepare_mmrm_data(&columns, &config)?;
    mmrm::fit_mmrm(prepared, &config)
}
