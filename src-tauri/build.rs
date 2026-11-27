fn main() {
    // Giao diện chạy qua localhost nên được coi là nguồn ngoài.
    // Mỗi lệnh của app phải được khai báo ở đây để sinh ra quyền allow-<tên-lệnh>.
    tauri_build::try_build(
        tauri_build::Attributes::new().app_manifest(tauri_build::AppManifest::new().commands(&[
            "win_close",
            "win_minimize",
            "win_toggle_pin",
            "win_is_pinned",
            "win_zoom_step",
            "win_menu",
            "ui_ready",
        ])),
    )
    .expect("tauri-build thất bại");
}
