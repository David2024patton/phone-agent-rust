//! Module 30-projects (KG2): projects and thread folders.
//! Shape from the original: projects group sessions by projectId,
//! the Projects screen lists projects with chat counts and a
//! create path, and folders group threads inside a project.
//! Thread assignment rides on the thread record itself
//! (projectId and folderId in app-core threads summaries),
//! so deleting a project never deletes a thread: the Java
//! face clears the assignment on its threads.
//! All limits and labels are named settings in core/01-config.
//! Diagnostics and telemetry carry event names and counts only,
//! never project names or thread content.
pub mod model;
pub mod store;
#[cfg(test)]
mod tests;
pub use model::{normalize_name, valid_id, Folder, Project};
pub use store::{
    create_folder, create_project, delete_folder, delete_project, list_json, load, rename_folder,
    rename_project,
};
pub const EVENT_PROJECT_CREATED: &str = "projects_created";
pub const EVENT_PROJECT_DELETED: &str = "projects_deleted";
pub const EVENT_FOLDER_CREATED: &str = "projects_folder_created";
pub const EVENT_THREAD_ASSIGNED: &str = "projects_thread_assigned";
