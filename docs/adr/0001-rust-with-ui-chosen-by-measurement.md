# Rust, with the UI library picked by measured idle memory

LiteTray is written in Rust (windows-rs for Windows APIs) because memory-safety bugs are the usual cause of crashes in long-running tray apps. The UI library is not picked by taste: a throwaway test (tray icon + flyout + one slider) is built in Slint and in plain Win32, and we keep Slint only if it idles under 15 MB of RAM and near 0% CPU, otherwise plain Win32. Tauri, egui, Iced and GPUI were rejected because each idles well above that budget (WebView2, GPU contexts) or, for GPUI, is built for the Zed editor with an unstable API.
