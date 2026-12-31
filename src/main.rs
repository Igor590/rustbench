use std::path::PathBuf;
use std::process::ExitCode;

use rustbench::io;
use rustbench::model::{Format, Project};

fn usage() -> &'static str {
    "rustbench — native Rust rebuild of Blockbench (CPM edition)\n\
     \n\
     USAGE:\n\
       rustbench [file.cpmproject|file.bbmodel]        open the editor (GUI)\n\
       rustbench --info <file>                         print project summary\n\
       rustbench --export-cpm <in> <out.cpmproject>    convert any supported file to CPM\n\
       rustbench --export-bbmodel <in> <out.bbmodel>   convert any supported file to bbmodel\n\
       rustbench --export <fmt> <in> <out>             export obj|stl|gltf|java|bedrock|png\n\
       rustbench --new-cpm <out.cpmproject>            write a fresh CPM starter project\n\
       rustbench --new-bbmodel <out.bbmodel>           write a fresh bbmodel project\n\
       rustbench --bench <file> [iterations]           time import/export round trips\n\
       rustbench --check-update                        check GitHub Releases for a newer version\n"
}

fn cmd_info(path: &PathBuf) -> anyhow::Result<()> {
    let t0 = std::time::Instant::now();
    let loaded = io::load_project_file(path)?;
    let dt = t0.elapsed();
    let p = &loaded.project;
    println!("name: {}", p.name);
    println!("format: {}", p.format.id());
    println!("resolution: {}x{}", p.texture_width, p.texture_height);
    println!("cubes: {}", p.cubes.len());
    println!("groups: {}", p.groups.len());
    println!("textures: {}", p.textures.len());
    for t in &p.textures {
        println!("  texture '{}' {}x{} (uv {}x{}, {} bytes png)", t.name, t.width, t.height, t.uv_width, t.uv_height, t.png.len());
    }
    println!("root parts: {}", p.root.len());
    println!("cpm animations: {}", p.cpm.animations.len());
    println!("extra files: {}", p.cpm.extra_files.len());
    println!("load time: {:.2} ms", dt.as_secs_f64() * 1000.0);
    for w in &loaded.warnings {
        println!("warning: {w}");
    }
    Ok(())
}

fn cmd_convert(input: &PathBuf, output: &PathBuf) -> anyhow::Result<()> {
    let t0 = std::time::Instant::now();
    let loaded = io::load_project_file(input)?;
    let t1 = std::time::Instant::now();
    let warnings = io::save_project_file(&loaded.project, output)?;
    let t2 = std::time::Instant::now();
    println!(
        "{} -> {} | load {:.2} ms, save {:.2} ms | cubes {} groups {}",
        input.display(),
        output.display(),
        (t1 - t0).as_secs_f64() * 1000.0,
        (t2 - t1).as_secs_f64() * 1000.0,
        loaded.project.cubes.len(),
        loaded.project.groups.len()
    );
    for w in loaded.warnings.iter().chain(warnings.iter()) {
        eprintln!("warning: {w}");
    }
    Ok(())
}

fn cmd_export(fmt: &str, input: &PathBuf, output: &PathBuf) -> anyhow::Result<()> {
    let format = io::export::ExportFormat::from_id(fmt)
        .ok_or_else(|| anyhow::anyhow!("unknown export format '{fmt}' (use obj, stl, gltf, java, bedrock, png)"))?;
    let t0 = std::time::Instant::now();
    let loaded = io::load_project_file(input)?;
    let t1 = std::time::Instant::now();
    io::export::write_export(&loaded.project, format, output, None)?;
    let t2 = std::time::Instant::now();
    println!(
        "exported {} ({}) | load {:.2} ms, compile+write {:.2} ms",
        output.display(),
        format.label(),
        (t1 - t0).as_secs_f64() * 1000.0,
        (t2 - t1).as_secs_f64() * 1000.0
    );
    for w in &loaded.warnings {
        eprintln!("warning: {w}");
    }
    Ok(())
}

fn cmd_new_cpm(out: &PathBuf) -> anyhow::Result<()> {
    let mut p = Project::new_cpm("untitled");
    p.format = Format::Cpm;
    let bytes = io::cpm::export_cpmproject(&p).0;
    std::fs::write(out, bytes)?;
    println!("wrote starter CPM project to {}", out.display());
    Ok(())
}

fn cmd_new_bbmodel(out: &PathBuf) -> anyhow::Result<()> {
    let p = Project::new_free("untitled");
    let text = io::bbmodel::export_bbmodel(&p)?;
    std::fs::write(out, text)?;
    println!("wrote starter bbmodel to {}", out.display());
    Ok(())
}

fn cmd_check_update() -> anyhow::Result<()> {
    let current = rustbench::update::CURRENT_VERSION;
    println!("current: v{current}");
    let release = rustbench::update::fetch_latest_release().map_err(|e| anyhow::anyhow!(e))?;
    println!("latest: v{} ({})", release.version, release.html_url);
    if let Some(exe) = &release.exe {
        match &exe.sha256 {
            Some(hash) => println!("asset: {} ({} bytes, sha256 {hash})", exe.name, exe.size),
            None => println!("asset: {} ({} bytes)", exe.name, exe.size),
        }
    }
    if rustbench::update::is_newer(current, &release.version) {
        println!("update available: v{}", release.version);
    } else {
        println!("up to date");
    }
    Ok(())
}

fn cmd_bench(path: &PathBuf, iters: usize) -> anyhow::Result<()> {
    let bytes = std::fs::read(path)?;
    let name = path.file_stem().and_then(|s| s.to_str()).unwrap_or("bench");
    let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
    let mut import_times = Vec::with_capacity(iters);
    let mut export_times = Vec::with_capacity(iters);
    let mut project = Project::default();
    for _ in 0..iters {
        let t0 = std::time::Instant::now();
        let loaded = if ext == "cpmproject" {
            io::cpm::import_cpmproject(&bytes, name)?
        } else {
            io::bbmodel::import_bbmodel(&bytes, name)?
        };
        import_times.push(t0.elapsed().as_secs_f64() * 1000.0);
        project = loaded.project;
    }
    for _ in 0..iters {
        let t0 = std::time::Instant::now();
        if ext == "cpmproject" {
            let _ = io::cpm::export_cpmproject(&project);
        } else {
            let _ = io::bbmodel::export_bbmodel(&project)?;
        }
        export_times.push(t0.elapsed().as_secs_f64() * 1000.0);
    }
    import_times.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    export_times.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let med = |v: &Vec<f64>| v[v.len() / 2];
    let avg = |v: &Vec<f64>| v.iter().sum::<f64>() / v.len() as f64;
    println!(
        "bench {} x{}: import median {:.3} ms (avg {:.3}), export median {:.3} ms (avg {:.3})",
        path.display(),
        iters,
        med(&import_times),
        avg(&import_times),
        med(&export_times),
        avg(&export_times)
    );
    Ok(())
}

fn load_icon() -> anyhow::Result<eframe::egui::IconData> {
    let image = image::load_from_memory(include_bytes!("../assets/icon.png"))?.into_rgba8();
    let (width, height) = image.dimensions();
    Ok(eframe::egui::IconData {
        rgba: image.into_raw(),
        width,
        height,
    })
}

fn run_gui(initial: Option<PathBuf>) -> anyhow::Result<()> {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1440.0, 900.0])
            .with_min_inner_size([1024.0, 640.0])
            .with_title("Rustbench")
            .with_app_id("rustbench")
            .with_icon(load_icon()?),
        ..Default::default()
    };
    eframe::run_native(
        "Rustbench",
        options,
        Box::new(move |cc| Ok(Box::new(rustbench::app::RustbenchApp::new(cc, initial)))),
    )
    .map_err(|e| anyhow::anyhow!("eframe error: {e}"))
}

fn run() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [] => run_gui(None),
        [flag] if flag == "--help" || flag == "-h" => {
            println!("{}", usage());
            Ok(())
        }
        [flag, path] if flag == "--info" => cmd_info(&PathBuf::from(path)),
        [flag, input, output] if flag == "--export-cpm" || flag == "--export-bbmodel" => {
            cmd_convert(&PathBuf::from(input), &PathBuf::from(output))
        }
        [flag, fmt, input, output] if flag == "--export" => cmd_export(fmt, &PathBuf::from(input), &PathBuf::from(output)),
        [flag, out] if flag == "--new-cpm" => cmd_new_cpm(&PathBuf::from(out)),
        [flag, out] if flag == "--new-bbmodel" => cmd_new_bbmodel(&PathBuf::from(out)),
        [flag] if flag == "--check-update" => cmd_check_update(),
        [flag, path] if flag == "--bench" => cmd_bench(&PathBuf::from(path), 50),
        [flag, path, iters] if flag == "--bench" => {
            let n: usize = iters.parse().unwrap_or(50).max(1);
            cmd_bench(&PathBuf::from(path), n)
        }
        [path] if !path.starts_with("--") => run_gui(Some(PathBuf::from(path))),
        _ => {
            eprintln!("{}", usage());
            Ok(())
        }
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e:#}");
            ExitCode::FAILURE
        }
    }
}
