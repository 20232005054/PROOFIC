pub mod core;

use serde::Serialize;
use std::str::FromStr;

#[derive(Debug, Clone, Copy)]
pub enum ClassificationSvmKind {
    CSvc,
    NuSvc,
}

impl FromStr for ClassificationSvmKind {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.trim().to_lowercase().as_str() {
            "c_svc" | "c-svc" | "svc" => Ok(Self::CSvc),
            "nu_svc" | "nu-svc" => Ok(Self::NuSvc),
            other => Err(format!("unsupported classification svm type: {other}")),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub enum RegressionSvmKind {
    EpsilonSvr,
    NuSvr,
}

impl FromStr for RegressionSvmKind {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.trim().to_lowercase().as_str() {
            "epsilon_svr" | "epsilon-svr" | "eps_svr" | "svr" => Ok(Self::EpsilonSvr),
            "nu_svr" | "nu-svr" => Ok(Self::NuSvr),
            other => Err(format!("unsupported regression svm type: {other}")),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub enum SvmKernelKind {
    Linear,
    Polynomial,
    Rbf,
    Sigmoid,
}

impl FromStr for SvmKernelKind {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.trim().to_lowercase().as_str() {
            "linear" => Ok(Self::Linear),
            "poly" | "polynomial" => Ok(Self::Polynomial),
            "rbf" => Ok(Self::Rbf),
            "sigmoid" => Ok(Self::Sigmoid),
            other => Err(format!("unsupported kernel type: {other}")),
        }
    }
}

#[derive(Debug, Clone)]
pub struct SvmTrainConfig {
    pub kernel: SvmKernelKind,
    pub degree: Option<i32>,
    pub gamma: Option<f64>,
    pub coef0: Option<f64>,
    pub c: Option<f64>,
    pub nu: Option<f64>,
    pub eps: Option<f64>,
    pub p: Option<f64>,
    pub shrinking: Option<bool>,
    pub probability: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SvmResolvedConfig {
    pub kernel_type: String,
    pub degree: i32,
    pub gamma: Option<f64>,
    pub coef0: f64,
    pub c: f64,
    pub nu: f64,
    pub eps: f64,
    pub p: Option<f64>,
    pub shrinking: bool,
    pub probability: bool,
}

#[derive(Serialize)]
pub struct SvmClassificationResult {
    pub svm_type: String,
    pub kernel_type: String,
    pub class_labels: Vec<usize>,
    pub predicted_labels: Vec<usize>,
    pub decision_values: Vec<Vec<f64>>,
    pub probabilities: Option<Vec<Vec<f64>>>,
    pub accuracy: f64,
    pub support_vector_count: usize,
    pub resolved_config: SvmResolvedConfig,
}

#[derive(Serialize)]
pub struct SvmClassificationPredictionResult {
    pub svm_type: String,
    pub kernel_type: String,
    pub class_labels: Vec<usize>,
    pub predicted_labels: Vec<usize>,
    pub decision_values: Vec<Vec<f64>>,
    pub probabilities: Option<Vec<Vec<f64>>>,
    pub support_vector_count: usize,
    pub resolved_config: SvmResolvedConfig,
}

#[derive(Serialize)]
pub struct SvmRegressionResult {
    pub svm_type: String,
    pub kernel_type: String,
    pub predictions: Vec<f64>,
    pub mae: f64,
    pub mse: f64,
    pub rmse: f64,
    pub r2: f64,
    pub support_vector_count: usize,
    pub resolved_config: SvmResolvedConfig,
}

#[derive(Serialize)]
pub struct SvmRegressionPredictionResult {
    pub svm_type: String,
    pub kernel_type: String,
    pub predictions: Vec<f64>,
    pub support_vector_count: usize,
    pub resolved_config: SvmResolvedConfig,
}

#[derive(Serialize)]
pub struct SvmClassificationCrossValidationFoldResult {
    pub fold: usize,
    pub train_size: usize,
    pub test_size: usize,
    pub accuracy: f64,
    pub support_vector_count: usize,
}

#[derive(Serialize)]
pub struct SvmClassificationCrossValidationResult {
    pub svm_type: String,
    pub kernel_type: String,
    pub class_labels: Vec<usize>,
    pub folds: Vec<SvmClassificationCrossValidationFoldResult>,
    pub mean_accuracy: f64,
    pub std_accuracy: f64,
    pub resolved_config: SvmResolvedConfig,
}

#[derive(Serialize)]
pub struct SvmRegressionCrossValidationFoldResult {
    pub fold: usize,
    pub train_size: usize,
    pub test_size: usize,
    pub mae: f64,
    pub mse: f64,
    pub rmse: f64,
    pub r2: f64,
    pub support_vector_count: usize,
}

#[derive(Serialize)]
pub struct SvmRegressionCrossValidationResult {
    pub svm_type: String,
    pub kernel_type: String,
    pub folds: Vec<SvmRegressionCrossValidationFoldResult>,
    pub mean_mae: f64,
    pub mean_mse: f64,
    pub mean_rmse: f64,
    pub mean_r2: f64,
    pub resolved_config: SvmResolvedConfig,
}

pub use core::{
    svm_classification_cross_validate_impl,
    svm_classification_impl,
    svm_classification_predict_impl,
    svm_regression_cross_validate_impl,
    svm_regression_impl,
    svm_regression_predict_impl,
};
