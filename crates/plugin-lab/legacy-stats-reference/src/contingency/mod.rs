pub mod chi_square;
pub mod from_categories;
pub mod fisher;
pub mod cramers_v;
pub mod two_by_two_independent;
pub mod paired_2x2;

pub use chi_square::{chi_square_independence_impl, ChiSquareResult};
pub use from_categories::{chi_square_from_categories_impl, ChiSquareFromCategoriesResult};
pub use fisher::{
    fisher_exact_impl,
    fisher_from_categories_impl,
    FisherAlternative,
    FisherExactResult,
    FisherFromCategoriesResult,
};
pub use cramers_v::{
    cramers_v_impl,
    cramers_v_from_categories_impl,
    CramersVResult,
    CramersVFromCategoriesResult,
};
pub use two_by_two_independent::{
    two_by_two_independent_impl,
    two_by_two_independent_from_categories_impl,
    RateSummary,
    TwoByTwoIndependentResult,
    TwoByTwoIndependentFromCategoriesResult,
};
pub use paired_2x2::{
    paired_two_by_two_impl,
    paired_two_by_two_from_categories_impl,
    PairedRateSummary,
    McNemarResult,
    KappaResult,
    PairedTwoByTwoResult,
    PairedTwoByTwoFromCategoriesResult,
};
