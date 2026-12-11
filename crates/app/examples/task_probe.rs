//! Checks the Task Scheduler code on a throwaway task: create, read, delete. Also shows whether
//! LiteTray's own sign-in task is there (read only).
fn main() {
    use litetray::sys;
    let name = "LiteTray-test-task";
    println!("LiteTray task present: {}", sys::task_xml("LiteTray").is_some());
    println!("create: {:?}", sys::create_task(name, r"C:\Windows\System32\notepad.exe"));
    println!("read back has notepad: {}", sys::task_xml(name).is_some_and(|x| x.to_lowercase().contains("notepad.exe")));
    println!("delete: {:?}", sys::delete_task(name));
    println!("gone: {}", sys::task_xml(name).is_none());
}
