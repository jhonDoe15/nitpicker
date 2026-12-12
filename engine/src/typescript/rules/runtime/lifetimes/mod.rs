//! Tasks started inside a region that disposes a resource and left running past it. Ported from
//! `resource-regions.mts` and `detached-forms.mts`.
mod forms;
pub mod no_task_outliving_resource;
mod regions;
