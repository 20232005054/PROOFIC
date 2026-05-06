pub mod one_way;
pub mod two_way;
pub mod multi_way;

pub use one_way::{one_way_ancova, OneWayAncovaResult, AncovaEffectResult, AdjustedGroupMean};
pub use two_way::{two_way_ancova, TwoWayAncovaResult};
pub use multi_way::{multi_way_ancova, MultiWayAncovaResult, SlopeHeterogeneityTest, TermResult};
