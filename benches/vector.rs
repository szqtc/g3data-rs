//! Run with cargo bench --locked --bench vector from the crate root.
//! Pass an optional directory to save the first frame of each case as raw BGRA.
use g3data_rs::{image_doc, model::LoadOptions};
use std::{path::Path, time::Instant};

fn main() {
    // cargo test --all-targets also starts harness-free benchmark binaries.
    if !std::env::args_os().any(|arg| arg == "--bench") {
        return;
    }
    let output = std::env::args_os().skip(1).find(|arg| arg != "--bench");
    if let Some(dir) = &output {
        std::fs::create_dir_all(dir).unwrap();
    }
    for ext in ["pdf", "svg"] {
        let path = format!("tests/fixtures/example_figure.{ext}");
        for scale in [1., 2., 4.] {
            let options = LoadOptions {
                scale: Some(scale),
                ..Default::default()
            };
            let load = || image_doc::load(Path::new(&path), &options).unwrap();
            let (w, h) = {
                let doc = load();
                if let Some(dir) = &output {
                    std::fs::write(
                        Path::new(dir).join(format!("{ext}-{scale}.bgra")),
                        doc.render.as_bytes(0).unwrap(),
                    )
                    .unwrap();
                }
                (doc.width, doc.height)
            };
            let mut times = [0.; 11];
            for time in &mut times {
                let start = Instant::now();
                let doc = std::hint::black_box(load());
                *time = start.elapsed().as_secs_f64() * 1000.;
                assert_eq!((doc.width, doc.height), (w, h));
            }
            times.sort_by(f64::total_cmp);
            println!(
                "{ext} {scale}x {w}x{h} median {:.2} ms (range {:.2}–{:.2})",
                times[5], times[0], times[10]
            );
        }
    }
}
