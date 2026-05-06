pub mod one_way;  // One-way ANOVA
pub mod two_way;  // Two-way ANOVA
pub mod repeated_measures;  // Repeated Measures ANOVA
pub mod multi_way;  // Multi-way ANOVA

pub use one_way::{
    one_way_anova,
    one_way_anova_posthoc,
    GroupStats,
    OneWayAnovaResult,
    OneWayPostHocResult,
    PostHocComparison,
    PostHocMethod,
};
pub use two_way::{
    two_way_anova,
    two_way_anova_posthoc,
    CellStats,
    TwoWayAnovaResult,
    TwoWayPostHocResult,
    TwoWayPostHocTarget,
};
pub use repeated_measures::{repeated_measures_anova, RepeatedMeasuresAnovaResult};
pub use multi_way::{multi_way_anova, MultiWayAnovaResult, MultiWayModelSummary, MultiWayTermResult};
