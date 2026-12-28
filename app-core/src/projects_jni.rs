//! KG2 projects JNI: thin wires over pa-projects. Root is files_dir/projects.
use crate::json_help::{jstring_to_string, string_to_jstring};
use crate::state;
use jni::objects::{JClass, JString};
use jni::sys::{jboolean, jlong, JNI_FALSE, JNI_TRUE};
use jni::JNIEnv;
use std::path::PathBuf;
fn root() -> Option<PathBuf> {
    state::with_state(|s| s.files_dir.join("projects"))
}
fn settings() -> pa_config::Settings {
    pa_config::Settings::default()
}
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeListProjects<'l>(
    mut env: JNIEnv<'l>,
    _c: JClass<'l>,
) -> JString<'l> {
    let j = root()
        .map(|r| pa_projects::list_json(&r))
        .unwrap_or_else(|| "[]".into());
    string_to_jstring(&mut env, &j)
}
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeCreateProject(
    mut env: JNIEnv,
    _c: JClass,
    id: JString,
    name: JString,
    now: jlong,
) -> jboolean {
    let (id, name) = (
        jstring_to_string(&mut env, &id),
        jstring_to_string(&mut env, &name),
    );
    let s = settings();
    match root() {
        Some(r)
            if s.projects_enabled
                && pa_projects::create_project(
                    &r,
                    &id,
                    &name,
                    now as i64,
                    s.projects_name_max_chars as usize,
                    s.projects_max_projects as usize,
                )
                .is_some() =>
        {
            state::diag_log(&format!(
                "{}: project created",
                pa_projects::EVENT_PROJECT_CREATED
            ));
            JNI_TRUE
        }
        _ => JNI_FALSE,
    }
}
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeRenameProject(
    mut env: JNIEnv,
    _c: JClass,
    id: JString,
    name: JString,
    now: jlong,
) -> jboolean {
    let (id, name) = (
        jstring_to_string(&mut env, &id),
        jstring_to_string(&mut env, &name),
    );
    let s = settings();
    match root() {
        Some(r)
            if pa_projects::rename_project(
                &r,
                &id,
                &name,
                now as i64,
                s.projects_name_max_chars as usize,
            ) =>
        {
            JNI_TRUE
        }
        _ => JNI_FALSE,
    }
}
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeDeleteProject(
    mut env: JNIEnv,
    _c: JClass,
    id: JString,
) -> jboolean {
    let id = jstring_to_string(&mut env, &id);
    match root() {
        Some(r) if pa_projects::delete_project(&r, &id) => {
            state::diag_log(&format!(
                "{}: project deleted",
                pa_projects::EVENT_PROJECT_DELETED
            ));
            JNI_TRUE
        }
        _ => JNI_FALSE,
    }
}
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeCreateFolder(
    mut env: JNIEnv,
    _c: JClass,
    pid: JString,
    fid: JString,
    name: JString,
    now: jlong,
) -> jboolean {
    let (pid, fid, name) = (
        jstring_to_string(&mut env, &pid),
        jstring_to_string(&mut env, &fid),
        jstring_to_string(&mut env, &name),
    );
    let s = settings();
    match root() {
        Some(r)
            if pa_projects::create_folder(
                &r,
                &pid,
                &fid,
                &name,
                now as i64,
                s.projects_folder_name_max_chars as usize,
                s.projects_max_folders_per_project as usize,
            )
            .is_some() =>
        {
            state::diag_log(&format!(
                "{}: folder created",
                pa_projects::EVENT_FOLDER_CREATED
            ));
            JNI_TRUE
        }
        _ => JNI_FALSE,
    }
}
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeRenameFolder(
    mut env: JNIEnv,
    _c: JClass,
    pid: JString,
    fid: JString,
    name: JString,
    now: jlong,
) -> jboolean {
    let (pid, fid, name) = (
        jstring_to_string(&mut env, &pid),
        jstring_to_string(&mut env, &fid),
        jstring_to_string(&mut env, &name),
    );
    let s = settings();
    match root() {
        Some(r)
            if pa_projects::rename_folder(
                &r,
                &pid,
                &fid,
                &name,
                now as i64,
                s.projects_folder_name_max_chars as usize,
            ) =>
        {
            JNI_TRUE
        }
        _ => JNI_FALSE,
    }
}
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeDeleteFolder(
    mut env: JNIEnv,
    _c: JClass,
    pid: JString,
    fid: JString,
) -> jboolean {
    let (pid, fid) = (
        jstring_to_string(&mut env, &pid),
        jstring_to_string(&mut env, &fid),
    );
    match root() {
        Some(r) if pa_projects::delete_folder(&r, &pid, &fid) => JNI_TRUE,
        _ => JNI_FALSE,
    }
}
