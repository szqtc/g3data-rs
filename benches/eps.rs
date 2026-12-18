//! cargo bench --locked --bench eps -- OUTPUT_DIR
//! Measure each renderer directly so a fallback cannot hide failures.
#[path = "../src/vector/postscript.rs"]
mod postscript;
use std::{
    path::{Path, PathBuf},
    process::Command,
    time::Instant,
};

fn gs(path: &Path, dpi: u32, tmp: &Path) -> image::RgbaImage {
    let status = Command::new("gs")
        .args(["-q", "-dSAFER", "-dBATCH", "-dNOPAUSE", "-sDEVICE=png16m"])
        .arg(format!("-r{dpi}"))
        .args(["-dEPSCrop", "-dFirstPage=1", "-dLastPage=1"])
        .arg(format!("-sOutputFile={}", tmp.display()))
        .arg(path)
        .status()
        .unwrap();
    assert!(status.success());
    let img = image::open(tmp).unwrap().into_rgba8();
    std::fs::remove_file(tmp).unwrap();
    img
}

fn main() {
    // cargo test --all-targets also starts harness-free benchmark binaries.
    if !std::env::args_os().any(|arg| arg == "--bench") {
        return;
    }
    let out = PathBuf::from(
        std::env::args_os()
            .skip(1)
            .find(|arg| arg != "--bench")
            .unwrap_or_else(|| "target/eps-comparison".into()),
    );
    std::fs::create_dir_all(&out).unwrap();
    let tmp = out.join(format!("gs-{}.png", std::process::id()));
    for (name, path) in [
        ("gnuplot", "tests/fixtures/gnuplot.eps"),
        ("mpl", "tests/fixtures/example_figure.eps"),
    ] {
        let path = Path::new(path).canonicalize().unwrap();
        for dpi in [150, 300, 600] {
            let mut times = [[0.; 11]; 2];
            for round in 0..12 {
                for i in [round % 2, 1 - round % 2] {
                    let start = Instant::now();
                    let img = if i == 0 {
                        gs(&path, dpi, &tmp)
                    } else {
                        postscript::render(&path, dpi as f32).unwrap()
                    };
                    let ms = start.elapsed().as_secs_f64() * 1000.;
                    if round == 0 {
                        let renderer = ["gs", "stet"][i];
                        println!(
                            "{name} {dpi} {renderer} {:?} first {ms:.2} ms",
                            img.dimensions()
                        );
                        img.save(out.join(format!("{name}-{dpi}-{renderer}.png")))
                            .unwrap();
                    } else {
                        times[i][round - 1] = ms;
                    }
                }
            }
            for row in &mut times {
                row.sort_by(f64::total_cmp);
            }
            println!(
                "{name} {dpi} median gs {:.2} ms stet {:.2} ms",
                times[0][5], times[1][5]
            );
        }
    }
}
