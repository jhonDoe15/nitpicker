//! `races/CheckThenWrite.java` and `races/Repositories.java`, with `classes/Beans.java`, which only they use:
//! rows read and then written without a lock, and the Spring Data repositories those rows come from.
pub mod beans;
pub mod check_then_write;
pub mod repositories;
