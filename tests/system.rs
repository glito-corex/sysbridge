use system_lib::*;

#[test]
fn clipboard_round_trip() {
    let text = "system_lib \u{e9} \u{2713}";
    clipboard::set_text(text).expect("set");
    assert_eq!(clipboard::get_text().expect("get").as_deref(), Some(text));
}

#[test]
fn system_information() {
    let info = system::info().expect("info");
    assert_eq!(info.os_name, "Windows");
    assert!(info.cpu_count > 0);
    assert!(info.total_memory >= info.available_memory);
    assert!(!info.host_name.is_empty());
    assert!(!info.user_name.contains('\0'));
}
