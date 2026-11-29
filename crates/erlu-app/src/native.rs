pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    use crate::mcp::ErluMcp;
    use erlu_core::*;
    use std::sync::{Arc, Mutex};
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.first().map(String::as_str) == Some("schema") {
        let schema = schemars::schema_for!(dfd::Document);
        println!("{}", serde_json::to_string_pretty(&schema)?);
        return Ok(());
    }
    if args.first().map(String::as_str) == Some("actions") {
        println!("{}", serde_json::to_string_pretty(&action_specs())?);
        return Ok(());
    }
    let file = args.iter().find(|s| !s.starts_with('-') && *s != "mcp");
    let startup_name = file.cloned();
    let engine = match file {
        Some(path) => Engine::from_file(&std::fs::read_to_string(path)?)?,
        None => Engine::default(),
    };
    let shared = Arc::new(Mutex::new(engine));
    if args.first().map(String::as_str) == Some("mcp") {
        let server = ErluMcp {
            shared,
            repaint: None,
        };
        return tokio::runtime::Runtime::new()?.block_on(crate::mcp::stdio(server));
    }
    let mcp = args.iter().any(|a| a == "--mcp");
    let startup = file.is_none();
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("erlu DFD editor")
            .with_icon(
                eframe::icon_data::from_png_bytes(include_bytes!("../../../assets/icons/erlu.png"))
                    .expect("Application icon"),
            )
            .with_inner_size([1150., 850.]),
        ..Default::default()
    };
    eframe::run_native(
        "erlu-dfd",
        options,
        Box::new(move |cc| {
            let mut app = crate::app::ErluApp::new(cc, shared.clone(), startup);
            if let Some(name) = &startup_name {
                app.set_file_name(name.clone());
            }
            if mcp {
                let token = uuid::Uuid::new_v4().to_string();
                app.ai_token = token.clone();
                let server = ErluMcp {
                    shared: shared.clone(),
                    repaint: Some(cc.egui_ctx.clone()),
                };
                std::thread::spawn(move || {
                    let result = tokio::runtime::Runtime::new()
                        .unwrap()
                        .block_on(crate::mcp::http(server, token));
                    if let Err(e) = result {
                        eprintln!("MCP server: {e}");
                    }
                });
            }
            Ok(Box::new(app))
        }),
    )
    .map_err(|e| e.to_string().into())
}
