//! Reproducible headless baseline benchmark for Phase 1.
//! Run in release mode with:
//! `cargo test --release baseline_bench -- --ignored --nocapture`

use atrocitus::assets::sprites::SpriteBank;
use atrocitus::engine::color::Color;
use atrocitus::engine::framebuffer::Framebuffer;
use atrocitus::engine::input::InputState;
use atrocitus::engine::lighting::{LightingEngine, LightingScratch, PointLight, ShadowCaster};
use atrocitus::engine::postprocess::{PostProcessScratch, PostProcessor};
use atrocitus::engine::render_backend::QualityPreset;
use atrocitus::engine::renderer::{DiffRenderer, RendererOptions, SubcellMode};
use atrocitus::game::classes::ClassKind;
use atrocitus::game::world::{ForestPartId, World};
use atrocitus::scenes::Scene;
use atrocitus::scenes::forest::ForestScene;
use atrocitus::scenes::lobby::LobbyScene;
use atrocitus::ui::UiCanvas;
use std::time::Instant;

const WARMUP_FRAMES: usize = 10;
const MEASURED_FRAMES: usize = 60;
const SIZES: [(usize, usize); 3] = [(120, 40), (160, 50), (200, 60)];

fn percentile(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let idx = ((sorted.len() - 1) as f64 * p).round() as usize;
    sorted[idx.min(sorted.len() - 1)]
}

fn summarize(label: &str, samples_ms: &mut [f64]) {
    samples_ms.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let p50 = percentile(samples_ms, 0.50);
    let p95 = percentile(samples_ms, 0.95);
    let p99 = percentile(samples_ms, 0.99);
    let mean = samples_ms.iter().sum::<f64>() / samples_ms.len().max(1) as f64;
    println!("  {label:<18} mean={mean:6.3}ms  p50={p50:6.3}ms  p95={p95:6.3}ms  p99={p99:6.3}ms");
}

fn bench_scene(name: &str, scene: &mut dyn Scene, bank: &SpriteBank, cols: usize, rows: usize) {
    let low = std::env::var("ATROCITUS_BENCH_QUALITY").as_deref() == Ok("low");
    if low {
        scene.set_post_process_config(QualityPreset::Low.post_process_config());
    }
    let h = rows * 2;
    scene.on_resize(cols, h);
    let mut fb = Framebuffer::new(cols, h);
    let mut ui = UiCanvas::new(cols, rows);
    let mut renderer = DiffRenderer::new(cols, rows);
    if low {
        renderer.set_options(RendererOptions {
            subcell_mode: SubcellMode::HalfBlock,
            ..RendererOptions::default()
        });
    }
    let mut out = Vec::with_capacity(256 * 1024);
    let input = InputState::new();

    for _ in 0..WARMUP_FRAMES {
        scene.update(1.0 / 60.0, &input, bank);
        fb.clear(Color::BLACK);
        ui.clear();
        scene.render(&mut fb, &mut ui, bank);
        out.clear();
        renderer.encode_to(&fb, &ui, &mut out).unwrap();
    }

    // Measure one full redraw after forcing invalidation.
    renderer.force_redraw();
    out.clear();
    let t_full = Instant::now();
    renderer.encode_to(&fb, &ui, &mut out).unwrap();
    let full_ms = t_full.elapsed().as_secs_f64() * 1000.0;
    let full_bytes = out.len();

    let mut update_ms = Vec::with_capacity(MEASURED_FRAMES);
    let mut render_ms = Vec::with_capacity(MEASURED_FRAMES);
    let mut encode_ms = Vec::with_capacity(MEASURED_FRAMES);
    let mut total_ms = Vec::with_capacity(MEASURED_FRAMES);
    let mut diff_bytes = Vec::with_capacity(MEASURED_FRAMES);

    for _ in 0..MEASURED_FRAMES {
        let t0 = Instant::now();
        scene.update(1.0 / 60.0, &input, bank);
        let t1 = Instant::now();
        fb.clear(Color::BLACK);
        ui.clear();
        scene.render(&mut fb, &mut ui, bank);
        let t2 = Instant::now();
        out.clear();
        renderer.encode_to(&fb, &ui, &mut out).unwrap();
        let t3 = Instant::now();

        update_ms.push((t1 - t0).as_secs_f64() * 1000.0);
        render_ms.push((t2 - t1).as_secs_f64() * 1000.0);
        encode_ms.push((t3 - t2).as_secs_f64() * 1000.0);
        total_ms.push((t3 - t0).as_secs_f64() * 1000.0);
        diff_bytes.push(out.len() as f64);
    }

    diff_bytes.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let avg_bytes = diff_bytes.iter().sum::<f64>() / diff_bytes.len() as f64;
    let p95_bytes = percentile(&diff_bytes, 0.95);
    let p50_total = {
        let mut sorted = total_ms.clone();
        sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
        percentile(&sorted, 0.50)
    };
    let max_fps = if p50_total > 0.0 {
        1000.0 / p50_total
    } else {
        0.0
    };

    println!(
        "\n[{name} @ {cols}x{rows}]  fb={cols}x{h}  detail={}  ceiling={max_fps:.1} FPS",
        fb.detail().map_or_else(
            || "off".to_owned(),
            |detail| format!("{}x{}", detail.width, detail.height)
        )
    );
    summarize("update", &mut update_ms);
    summarize("render", &mut render_ms);
    summarize("encode", &mut encode_ms);
    summarize("total_cpu", &mut total_ms);
    println!(
        "  ansi_bytes         full={full_bytes}B ({full_ms:.3}ms)  diff_avg={avg_bytes:.0}B  diff_p95={p95_bytes:.0}B"
    );
}

fn bench_isolated_passes(cols: usize, rows: usize) {
    let dw = cols * 2;
    let dh = rows * 4;
    let mut fb = Framebuffer::new(dw, dh);
    fb.clear(Color::rgb(64, 58, 72));
    for i in 0..48 {
        fb.set_pixel(
            (i * 11) % dw as i32,
            (i * 7) % dh as i32,
            Color::rgb(255, 195, 92),
        );
    }
    let lights: Vec<PointLight> = (0..10)
        .map(|i| PointLight {
            x: (i as f32 + 0.5) * (dw as f32 / 10.0),
            y: dh as f32 * 0.5,
            radius: 110.0,
            intensity: 1.0,
            color: Color::rgb(255, 165, 65),
            flicker_amount: 0.06,
        })
        .collect();
    let casters: Vec<ShadowCaster> = (0..24)
        .map(|i| ShadowCaster {
            x: (i as f32 + 0.5) * (dw as f32 / 24.0),
            y: dh as f32 * 0.55,
            width: 24.0,
            height: 28.0,
        })
        .collect();
    let lighting = LightingEngine {
        ambient: Color::rgb(81, 87, 102),
    };

    let mut shadow_ms = Vec::with_capacity(MEASURED_FRAMES);
    let mut light_ms = Vec::with_capacity(MEASURED_FRAMES);
    let mut bloom_ms = Vec::with_capacity(MEASURED_FRAMES);
    let mut fog_ms = Vec::with_capacity(MEASURED_FRAMES);
    let mut dither_ms = Vec::with_capacity(MEASURED_FRAMES);
    let mut vignette_ms = Vec::with_capacity(MEASURED_FRAMES);
    let mut lighting_scratch = LightingScratch::default();
    let mut post_scratch = PostProcessScratch::new();

    // Warm up LUTs and reusable scratch buffers so timings match steady-state 60 FPS frames.
    lighting.apply_lighting_cached(&mut fb, &lights, 0, 0, 0.0, &mut lighting_scratch);
    PostProcessor::apply_emissive_bloom_cached(&mut fb, 185, 0.44, 3, &mut post_scratch);
    PostProcessor::apply_drifting_fog_cached(&mut fb, 0.0, &mut post_scratch);
    PostProcessor::apply_vignette_cached(&mut fb, 0.38, &mut post_scratch);

    for i in 0..MEASURED_FRAMES {
        let t = i as f32 * (1.0 / 60.0);
        fb.clear(Color::rgb(64, 58, 72));
        for k in 0..48 {
            fb.set_pixel(
                (k * 11) % dw as i32,
                (k * 7) % dh as i32,
                Color::rgb(255, 195, 92),
            );
        }

        let t0 = Instant::now();
        lighting.render_shadows(&mut fb, &lights[0], &casters, 0, 0);
        let t1 = Instant::now();
        lighting.apply_lighting_cached(&mut fb, &lights, 0, 0, t, &mut lighting_scratch);
        let t2 = Instant::now();
        PostProcessor::apply_emissive_bloom_cached(&mut fb, 185, 0.44, 3, &mut post_scratch);
        let t3 = Instant::now();
        PostProcessor::apply_drifting_fog_cached(&mut fb, t, &mut post_scratch);
        let t4 = Instant::now();
        PostProcessor::apply_film_grain(&mut fb, 0);
        let t5 = Instant::now();
        PostProcessor::apply_vignette_cached(&mut fb, 0.38, &mut post_scratch);
        let t6 = Instant::now();

        shadow_ms.push((t1 - t0).as_secs_f64() * 1000.0);
        light_ms.push((t2 - t1).as_secs_f64() * 1000.0);
        bloom_ms.push((t3 - t2).as_secs_f64() * 1000.0);
        fog_ms.push((t4 - t3).as_secs_f64() * 1000.0);
        dither_ms.push((t5 - t4).as_secs_f64() * 1000.0);
        vignette_ms.push((t6 - t5).as_secs_f64() * 1000.0);
    }

    println!(
        "\n[Isolated 2x detail passes (cached) @ {cols}x{rows} ({dw}x{dh} px, 10 lights, 24 casters)]"
    );
    summarize("shadows", &mut shadow_ms);
    summarize("apply_lighting", &mut light_ms);
    summarize("emissive_bloom", &mut bloom_ms);
    summarize("drifting_fog", &mut fog_ms);
    summarize("bayer_dither", &mut dither_ms);
    summarize("vignette", &mut vignette_ms);
    println!(
        "  bloom_reused_buf   {}B (0B/frame steady-state alloc)",
        post_scratch.bloom_buffer_bytes()
    );
}

#[test]
#[ignore]
fn run_phase1_baseline_bench() {
    let t_bank = Instant::now();
    let bank = SpriteBank::build();
    println!(
        "SpriteBank::build() = {:.2}ms",
        t_bank.elapsed().as_secs_f64() * 1000.0
    );

    for &(cols, rows) in &SIZES {
        let mut lobby = LobbyScene::new(World::build(240, 160));
        bench_scene("LobbyScene (Hub)", &mut lobby, &bank, cols, rows);

        let mut chapel = ForestScene::new(Some(ClassKind::Mage), ForestPartId::Chapel, 0);
        bench_scene("Forest (Chapel)", &mut chapel, &bank, cols, rows);

        let mut deep = ForestScene::new(Some(ClassKind::Hunter), ForestPartId::DeepForest, 0);
        bench_scene("Forest (Deep)", &mut deep, &bank, cols, rows);

        let mut boss = ForestScene::new(Some(ClassKind::Knight), ForestPartId::CastleKeep, 0);
        // Move player near dais so the Greatwood wakes into 3D perspective mode.
        let mut enter = InputState::new();
        enter.press_key_for_test(atrocitus::engine::input::VirtualKey::W);
        for _ in 0..80 {
            boss.update(1.0 / 60.0, &enter, &bank);
        }
        bench_scene("Boss (Keep 3D)", &mut boss, &bank, cols, rows);

        bench_isolated_passes(cols, rows);
    }

    // Report static buffer footprints (bytes) for the 200x60 worst-case resolution.
    let (cols, rows) = (200usize, 60usize);
    let fb_bytes = cols * (rows * 2) * std::mem::size_of::<Color>();
    let detail_bytes = (cols * 2) * (rows * 4) * std::mem::size_of::<Color>();
    let bloom_scratch_bytes = (cols * 2) * (rows * 4) * std::mem::size_of::<[f32; 3]>() * 2;
    println!(
        "\n[Buffer footprint @ {cols}x{rows}]  fb={fb_bytes}B  detail={detail_bytes}B  bloom_reused_capacity={bloom_scratch_bytes}B (0B/frame steady-state)"
    );
}
