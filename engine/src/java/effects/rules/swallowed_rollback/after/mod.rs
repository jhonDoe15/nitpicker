//! What the code does after a failure: where the exception goes, and whether the method returns all the same.
//!
//! The path from the failing call is followed with what is known about the locals on it (`values`): a flag that is
//! still `false`, a result that is still `null`. A condition nothing decides goes both ways, unless it depends on
//! what the handler left behind or on what the failure skipped (`effects`) and only one of its sides goes on.
pub mod calls;
pub mod effects;
pub mod follow;
pub mod path;
pub mod values;
