//! Tasks started inside a region that disposes a resource and left running past it.
mod forms;
pub mod no_task_outliving_resource;
mod regions;
