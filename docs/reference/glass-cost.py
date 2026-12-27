"""Run the phase 0 or --phase1 CPU microbenchmark from the checkout root after cargo fetch."""
from pathlib import Path
import sys
from subprocess import check_output, run
from tempfile import TemporaryDirectory


def baseline(path, revision="1e8ba15"):
    return check_output(["git", "show", f"{revision}:{path}"], text=True)


# Keep the original motion and raster code. Substitute plain f32 for GPUI
# coordinates and exclude everything from image hand-off to presentation.
source = baseline("src/glass.rs")
motion = source[source.index("const TRACK"):source.index("    fn paint(")]
raster = source[source.index("            let w = (self.width"):source.index("            let image = Arc")]
control = source[source.index("        let lens = Lens::new"):source.index("        let (w, h) = surface.dimensions")]
if "--phase1" in sys.argv:
    source = baseline("src/glass.rs", "7fd66a6")
    spring = baseline("src/motion.rs", "7fd66a6").split("#[cfg(test)]")[0]
    # Only skip the window-dependent paint wrapper. Keep rasterize intact.
    motion = (spring[spring.index("pub const DEFAULT_EASE"):] +
              source[source.index("const TRACK"):source.index("    /// The host owns")] +
              source[source.index("    pub(crate) fn press("):source.index("    fn paint(")])
    motion = motion.replace("gpui::Rgba", "Tint")
    motion += """
}
#[derive(Clone, Copy)]
struct Tint { r: f32, g: f32, b: f32, a: f32 }
impl Lens {
"""
    raster = """
        let c = surface.gray as f32 / 255.;
        let tint = (surface.dimensions == BUTTON).then_some(Tint { r:c, g:c, b:c, a:1. });
        let image = self.rasterize(surface, tint, scale);
"""
    control = source[source.index("        let lens = Lens::new"):source.index("        let (w, h) = surface.dimensions", source.index("        let lens = Lens::new"))]
main = """
#![allow(dead_code)]
use image::{Rgba, RgbaImage};
use std::{hint::black_box, time::Instant};

type Pixels = f32;
#[derive(Clone, Copy)]
struct Point<T> { x: T, y: T }
impl std::ops::Sub for Point<f32> {
    type Output = Self;
    fn sub(self, p: Self) -> Self { Point { x: self.x-p.x, y: self.y-p.y } }
}
""" + motion + """
    fn raster(self, surface: Surface, scale: f32) -> RgbaImage {
""" + raster + """
        image
    }
}

struct Demo { stripes: bool }
impl Demo {
    fn draw(&self, state: &Motion, button: bool, scale: f32) -> usize {
""" + control + """
        if black_box(lens).mix > 0. {
            black_box(lens.raster(surface, scale)).len()
        } else { 0 }
    }
}

fn sample(label: &str, count: usize, active: usize, button: bool, glass: bool, scale: f32) {
    let mut controls: Vec<_> = (0..=GRID_SIZE).map(|_| Motion::default()).collect();
    let start = if button { BUTTON_ID } else { 0 };
    for state in &mut controls[start..start + active] {
        state.press(Point { x: 0., y: 0. });
    }
    let demo = Demo { stripes: false };
    let mut timings = Vec::with_capacity(1000);
    let mut bytes = 0;
    for frame in 0..1100_i32 {
        let x = 17. - ((frame % 14 - 7) * 2).abs() as f32;
        for state in &mut controls[start..start + active] {
            state.drag(Point { x, y: 0. }, button);
        }
        let begin = Instant::now();
        let mut moving = false;
        for (index, control) in controls.iter_mut().enumerate() {
            moving |= control.advance(1. / 60., index == BUTTON_ID, glass, false);
        }
        black_box(moving);
        let size: usize = controls[start..start + count].iter()
            .map(|state| demo.draw(state, button, scale)).sum();
        let elapsed = begin.elapsed().as_nanos();
        if frame >= 100 {
            timings.push(elapsed);
            bytes += size;
        }
    }
    timings.sort_unstable();
    println!("{label:16} {scale}x glass={glass:5} {:8} B   median {:8.2} us   p95 {:8.2} us",
        bytes / 1000, timings[499] as f64 / 1000., timings[949] as f64 / 1000.);
}

fn main() {
    for glass in [false, true] {
        sample("idle 100", 100, 0, false, glass, 1.);
    }
    for scale in [1., 2.] {
        for glass in [false, true] {
            sample("drag 1/100", 100, 1, false, glass, scale);
            sample("button", 1, 1, true, glass, scale);
        }
        sample("drag 1/1", 1, 1, false, true, scale);
        sample("drag 100/100", 100, 100, false, true, scale);
    }
}
"""

with TemporaryDirectory() as work:
    root = Path(work)
    image = next(line for line in baseline("Cargo.toml").splitlines() if line.startswith("image ="))
    (root / "Cargo.toml").write_text(
        '[package]\nname="glass-cost"\nversion="0.0.0"\nedition="2024"\n[dependencies]\n' + image + "\n"
    )
    (root / "Cargo.lock").write_text(baseline("Cargo.lock"))
    (root / "src").mkdir()
    (root / "src/main.rs").write_text(main)
    run(["cargo", "run", "--release", "--offline"], cwd=root, check=True)
