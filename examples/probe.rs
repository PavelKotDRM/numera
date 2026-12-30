//! Minimal load probe used to select the initial budgets, before language rules.
use std::{hint::black_box, time::Instant};

fn main() {
    let source = "9".repeat(1024);
    let response = vec!["девять"; 1024].join(" ");
    let payload = serde_json::to_string(&source).unwrap();
    let mut samples = Vec::new();
    for _ in 0..2000 {
        let start = Instant::now();
        let s: String = serde_json::from_str(black_box(&payload)).unwrap();
        let n: num_bigint::BigInt = s.parse().unwrap();
        black_box(n.to_string());
        black_box(serde_json::to_vec(black_box(&response)).unwrap());
        samples.push(start.elapsed());
    }
    samples.sort();
    println!(
        "digits={} response_bytes={} median={:?} p99={:?}",
        source.len(),
        response.len(),
        samples[1000],
        samples[1980]
    );
    #[cfg(feature = "gui")]
    {
        let gui = eframe::egui::Context::default();
        let mut frame = gui.run_ui(Default::default(), |ctx| {
            eframe::egui::CentralPanel::default().show(ctx, |ui| {
                ui.label("Numbers and formulas");
            });
        });
        println!("egui shapes={}", frame.shapes.len());
        frame.textures_delta.clear();
    }
    #[cfg(feature = "http")]
    {
        let _router = axum::Router::<()>::new()
            .route("/v1/convert", axum::routing::post(|| async { "probe" }));
    }
}
