pub mod types;
pub mod mann_whitney;
pub mod wilcoxon_signed_rank;
pub mod kruskal_wallis;

pub use types::{Alternative, KruskalWallisResult, MannWhitneyUResult, WilcoxonSignedRankResult};
pub use mann_whitney::mann_whitney_u_impl;
pub use wilcoxon_signed_rank::{
    wilcoxon_signed_rank_one_sample_impl,
    wilcoxon_signed_rank_paired_impl,
};
pub use kruskal_wallis::kruskal_wallis_impl;