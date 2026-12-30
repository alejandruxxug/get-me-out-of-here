//! Shot map: the emails and applications sent abroad, on an animated map.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod claude;
mod map;
mod pathway;
mod pixel;
mod scout;
mod theme;
mod tiles;
mod todo;

use app::{App, Source};
use eframe::egui;
use std::{path::PathBuf, process::exit, time::Duration};

const HELP: &str = "Shot map: the emails and applications you sent abroad, on a map.

  --data <file.json>       the shots file (else SHOT_MAP_DATA, else ~/.get-me-out-of-here/shots.json)
  --sample                 show the sample data
  --screenshot <out.png>   save a picture of the finished map and exit
  --view <map|todo|scout|pathway>  the view to open with
  --size <width>x<height>  window size, 1280x800 if left out";

#[derive(Default)]
struct Args {
    data: Option<PathBuf>,
    sample: bool,
    screenshot: Option<PathBuf>,
    size: Option<[f32; 2]>,
    view: Option<app::View>,
    #[cfg(debug_assertions)]
    stage: app::Stage,
}

fn args() -> Result<Args, String> {
    let mut out = Args::default();
    let mut args = std::env::args_os().skip(1);
    while let Some(arg) = args.next() {
        let name = arg.to_string_lossy().into_owned();
        let mut value = || args.next().ok_or(format!("{name} needs a value"));
        match name.as_str() {
            "--data" => out.data = Some(value()?.into()),
            "--sample" => out.sample = true,
            "--screenshot" => out.screenshot = Some(value()?.into()),
            "--size" => {
                let text = value()?.to_string_lossy().into_owned();
                let size = text
                    .split_once('x')
                    .and_then(|(w, h)| Some([w.parse().ok()?, h.parse().ok()?]));
                let fits = |s: &[f32; 2]| s.iter().all(|n| (300.0..=8000.0).contains(n));
                out.size = Some(size.filter(fits).ok_or("--size looks like 1280x800")?);
            }
            #[cfg(debug_assertions)]
            "--row" => out.stage.row = value()?.to_string_lossy().parse().ok(),
            #[cfg(debug_assertions)]
            "--city" => out.stage.city = value()?.to_string_lossy().parse().ok(),
            #[cfg(debug_assertions)]
            "--zoom" => out.stage.zoom = value()?.to_string_lossy().parse().ok(),
            #[cfg(debug_assertions)]
            "--project" => out.stage.project = Some(value()?.to_string_lossy().into()),
            #[cfg(debug_assertions)]
            "--point" => {
                let text = value()?.to_string_lossy().into_owned();
                out.stage.point = text
                    .split_once(',')
                    .and_then(|(x, y)| Some([x.parse().ok()?, y.parse().ok()?]));
            }
            "--view" => {
                let text = value()?;
                let view = app::View::named(&text.to_string_lossy());
                out.view = Some(view.ok_or("--view is map, todo, scout or pathway")?);
            }
            #[cfg(debug_assertions)]
            "--tab" => out.stage.tab = Some(value()?.to_string_lossy().into()),
            #[cfg(debug_assertions)]
            "--places" => out.stage.places = true,
            #[cfg(debug_assertions)]
            "--ask" => out.stage.ask = true,
            "-h" | "--help" => {
                println!("{HELP}");
                exit(0);
            }
            _ => return Err(format!("Unknown option {name}")),
        }
    }
    Ok(out)
}

fn source(args: &Args) -> Source {
    if args.sample {
        return Source {
            path: None,
            chosen: false,
        };
    }
    let named = std::env::var_os("SHOT_MAP_DATA")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from);
    if let Some(path) = args.data.clone().or(named) {
        let path = std::path::absolute(&path).unwrap_or(path);
        return Source {
            path: Some(path),
            chosen: true,
        };
    }
    let path = std::env::home_dir().map(|h| h.join(".get-me-out-of-here").join("shots.json"));
    Source {
        path,
        chosen: false,
    }
}

fn main() -> eframe::Result {
    let args = args().unwrap_or_else(|e| {
        eprintln!("{e}\n\n{HELP}");
        exit(2);
    });
    let size = args.size.unwrap_or([1280.0, 800.0]);
    let viewport = egui::ViewportBuilder::default()
        .with_title("Shot map")
        .with_inner_size(size)
        .with_min_inner_size([size[0].min(900.0), size[1].min(600.0)]);
    let options = eframe::NativeOptions {
        viewport,
        centered: true,
        ..Default::default()
    };
    if args.screenshot.is_some() {
        std::thread::spawn(|| {
            std::thread::sleep(Duration::from_secs(20));
            eprintln!("The picture was not ready after 20 seconds");
            exit(1);
        });
    }
    let source = source(&args);
    eframe::run_native(
        "Shot map",
        options,
        Box::new(move |cc| {
            theme::install(&cc.egui_ctx);
            #[cfg_attr(not(debug_assertions), expect(unused_mut))]
            let mut app = App::new(source, args.view.unwrap_or(app::View::Map), args.screenshot);
            #[cfg(debug_assertions)]
            app.stage(&cc.egui_ctx, args.stage);
            app.watch(&cc.egui_ctx);
            Ok(Box::new(app))
        }),
    )
}
