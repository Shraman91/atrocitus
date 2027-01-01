use atrocitus::assets::SpriteBank;
use atrocitus::engine::cli::LaunchConfig;
use atrocitus::engine::profiler::{FrameProfiler, ProfilerSample};
use atrocitus::engine::render_backend::{
    resolve_backend, RenderError, RenderFrame, RenderStats, RendererChoice, Viewport,
};
use atrocitus::engine::renderer::RendererOptions;
use atrocitus::engine::{
    self, verify_truecolor_support, CursorRenderer, CursorStyle, DiffRenderer, Framebuffer,
    InputState, TerminalCapabilities, TerminalGuard, Time, FIXED_DT_SECS, MIN_TERMINAL_COLS,
    MIN_TERMINAL_ROWS,
};
use atrocitus::engine::input::VirtualKey;
use atrocitus::scenes::{SceneManager, TitleScene};
use atrocitus::ui::UiCanvas;
use crossterm::event::{self, Event};
use std::io;
use std::time::{Duration, Instant};

#[cfg(test)]
mod baseline_bench;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // 0. Parse CLI configuration before touching terminal raw mode.
    let launch_cfg = match LaunchConfig::from_env() {
        Ok(cfg) => cfg,
        Err(msg) => {
            eprintln!("{msg}");
            std::process::exit(2);
        }
    };
    if launch_cfg.show_help {
        println!("{}", LaunchConfig::USAGE);
        return Ok(());
    }
    if launch_cfg.validate_assets {
        let (frames, clips) = atrocitus::assets::mantles::validate(std::path::Path::new("assets"))?;
        println!(
            "Validated {frames} mantle frames and {clips} directional clips across five classes."
        );
        return Ok(());
    }
    atrocitus::game::save::configure_save_directories();
    if let Some(mods_dir) = &launch_cfg.mods_dir {
        for warning in atrocitus::game::mods::initialize_from_dir(mods_dir) {
            eprintln!("Mod warning: {warning}");
        }
    }

    // 1. Optional native GPU window path when built with `--features gpu`.
    #[cfg(feature = "gpu")]
    if matches!(launch_cfg.renderer, RendererChoice::Gpu | RendererChoice::Auto) {
        let gpu_opts = engine::gpu::GpuOptions {
            pipeline: launch_cfg.gpu_pipeline,
            fullscreen: launch_cfg.fullscreen,
            vsync: launch_cfg.vsync,
            integer_scale: launch_cfg.integer_scale,
            crt: launch_cfg.crt,
        };
        match engine::gpu::run_gpu_app(
            gpu_opts,
            launch_cfg.quality,
            launch_cfg.mute,
            launch_cfg.debug_render,
        ) {
            Ok(()) => return Ok(()),
            Err(err) if launch_cfg.renderer == RendererChoice::Gpu => {
                eprintln!("{err}");
                std::process::exit(1);
            }
            Err(err) => {
                eprintln!("Notice: {err} (falling back to terminal renderer)");
            }
        }
    }

    // 2. Resolve requested terminal backend cleanly prior to raw mode or terminal probing.
    let (mut term_cols, mut term_rows) =
        TerminalGuard::get_size().unwrap_or((MIN_TERMINAL_COLS, MIN_TERMINAL_ROWS));
    let mut viewport = Viewport::from_terminal(term_cols as usize, term_rows as usize);

    let effective_choice = if cfg!(feature = "gpu") && launch_cfg.renderer == RendererChoice::Auto
    {
        RendererChoice::Terminal
    } else {
        launch_cfg.renderer
    };
    let (mut backend, fallback_notice) =
        match resolve_backend(effective_choice, launch_cfg.quality, viewport) {
            Ok(res) => res,
            Err(err) => {
                eprintln!("{err}");
                std::process::exit(1);
            }
        };
    if let Some(notice) = fallback_notice {
        eprintln!("Notice: {notice} (falling back to terminal renderer)");
    }

    // 2. Verify TrueColor terminal support when activating the terminal backend.
    let mut post_process = launch_cfg.quality.post_process_config();
    if backend.capabilities().backend_name == "terminal" {
        if let Err(err_msg) = verify_truecolor_support() {
            eprintln!("{}", err_msg);
            std::process::exit(1);
        }
        let term_caps = TerminalCapabilities::detect();
        let subcell_mode = term_caps.preferred_subcell(launch_cfg.subcell);
        post_process = launch_cfg.quality.terminal_post_process(subcell_mode);
        backend.set_renderer_options(RendererOptions {
            subcell_mode,
            sync_output: launch_cfg.sync_output && term_caps.sync_output,
            color_step: launch_cfg.color_step,
        });
        (term_cols, term_rows) = TerminalGuard::get_size()?;
        viewport = Viewport::from_terminal(term_cols as usize, term_rows as usize);
        backend.resize(viewport)?;
    }

    // 3. Initialize RAII Terminal Guard (Raw mode, Alternate Screen, Mouse capture, Panic Hook)
    let _guard = TerminalGuard::init()?;
    let _audio = engine::audio::initialize_with_mute(launch_cfg.mute);

    // 4. Precompute procedural sprites & assets
    let sprite_bank = SpriteBank::build();

    // 5. Initialize Framebuffer, UiCanvas & resize warning renderer
    let mut resize_renderer = DiffRenderer::new(term_cols as usize, term_rows as usize);
    let mut framebuffer = Framebuffer::new(viewport.pixel_width, viewport.pixel_height);
    let mut ui = UiCanvas::new(viewport.cols, viewport.rows);

    // 6. Initialize Scene State Machine & Clock
    let mut scene_mgr = SceneManager::with_settings(
        Box::new(TitleScene::new()), atrocitus::game::settings::UserSettings::load(),
    );
    scene_mgr.set_post_process_config(post_process);
    scene_mgr.on_resize(framebuffer.width, framebuffer.height);
    let mut input = InputState::new();
    input.set_bindings(&scene_mgr.user_settings().bindings);
    let mut time = Time::new();
    let mut total_time = 0.0f32;
    let mut is_too_small = term_cols < MIN_TERMINAL_COLS || term_rows < MIN_TERMINAL_ROWS;
    let mut debug_layout = false;
    let mut profiler_enabled = launch_cfg.debug_render;
    let mut profiler = FrameProfiler::new();
    let mut last_stats = RenderStats::default();

    // 7. Main Game Loop (60 Hz fixed timestep with decoupled rendering)
    while !scene_mgr.is_quitting {
        let frame_start = Instant::now();
        let (steps, now) = time.update();

        // 1. Prepare input state for the current frame
        input.begin_frame(now);

        // 2. Poll and dispatch all incoming terminal events
        while event::poll(Duration::ZERO)? {
            let ev = event::read()?;
            match ev {
                Event::Resize(new_cols, new_rows) => {
                    term_cols = new_cols;
                    term_rows = new_rows;
                    is_too_small = term_cols < MIN_TERMINAL_COLS || term_rows < MIN_TERMINAL_ROWS;

                    if !is_too_small {
                        viewport = Viewport::from_terminal(term_cols as usize, term_rows as usize);
                        resize_renderer.resize(viewport.cols, viewport.rows);
                        backend.resize(viewport)?;
                        framebuffer.resize(viewport.pixel_width, viewport.pixel_height);
                        ui.resize(viewport.cols, viewport.rows);
                        scene_mgr.on_resize(viewport.pixel_width, viewport.pixel_height);
                    }
                }
                Event::Key(key_event) => {
                    input.process_key_event(key_event, frame_start);
                }
                Event::Mouse(mouse_event) => {
                    input.process_mouse_event(mouse_event, 0.0, 0.0);
                }
                Event::FocusLost => {
                    input.clear_all_held();
                }
                _ => {}
            }
        }

        // Live resize barrier if terminal is smaller than 120x40
        if is_too_small {
            resize_renderer.render_resize_warning(
                term_cols,
                term_rows,
                MIN_TERMINAL_COLS,
                MIN_TERMINAL_ROWS,
            )?;
            backend.force_redraw();
            std::thread::sleep(Duration::from_millis(50));
            continue;
        }

        // Toggle layout debug rects on F2 and live profiler on F10
        if steps > 0 && input.just_pressed(VirtualKey::F2) {
            debug_layout = !debug_layout;
        }
        if steps > 0 && input.just_pressed(VirtualKey::F10) {
            profiler_enabled = !profiler_enabled;
        }

        // 3. Run fixed-timestep updates
        let update_start = Instant::now();
        for _ in 0..steps {
            total_time += FIXED_DT_SECS;
            scene_mgr.update(FIXED_DT_SECS, &input, &sprite_bank);
            input.set_bindings(&scene_mgr.user_settings().bindings);
            input.consume_edges();
            if scene_mgr.is_quitting {
                break;
            }
        }
        let update_ms = update_start.elapsed().as_secs_f32() * 1000.0;

        if scene_mgr.is_quitting {
            break;
        }

        // Decoupled Frame Render
        let render_start = Instant::now();
        framebuffer.clear(engine::Color::BLACK);
        ui.clear();
        scene_mgr.render(&mut framebuffer, &mut ui, &sprite_bank);

        // Optional F2 layout debugger overlays
        if debug_layout {
            ui.draw_debug_rects();
        }

        // In-game custom reticle / ember cursor in framebuffer
        CursorRenderer::draw(
            &mut framebuffer,
            input.mouse_pos.0,
            input.mouse_pos.1,
            CursorStyle::Default,
            total_time,
            input.mouse_ever_detected,
        );
        let render_ms = render_start.elapsed().as_secs_f32() * 1000.0;

        if profiler_enabled {
            let detail = format!(
                "ANSI: {}B / {} cells",
                last_stats.bytes_encoded, last_stats.cells_changed
            );
            profiler.draw_overlay(
                &mut ui,
                backend.capabilities().backend_name,
                launch_cfg.quality.as_str(),
                time.current_fps,
                &detail,
            );
        } else if debug_layout {
            let hud = format!("{:.0} FPS", time.current_fps);
            let fps_col = ui.cols.saturating_sub(hud.len() + 2);
            ui.print(fps_col, 0, &hud, engine::Color::rgb(130, 145, 175), None);
        }

        let encode_start = Instant::now();
        let frame = RenderFrame::from_dual_layer(viewport, launch_cfg.quality, &framebuffer, &ui);
        match backend.render(&frame) {
            Ok(stats) => last_stats = stats,
            Err(RenderError::Io(e)) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(Box::new(e)),
        }
        let encode_ms = encode_start.elapsed().as_secs_f32() * 1000.0;
        let frame_ms = frame_start.elapsed().as_secs_f32() * 1000.0;
        profiler.push(ProfilerSample {
            frame_ms,
            update_ms,
            render_ms,
            encode_ms,
            ansi_bytes: last_stats.bytes_encoded,
            cells_changed: last_stats.cells_changed,
            entities: last_stats.sprites_submitted,
            particles: last_stats.particles_submitted,
        });

        // Frame rate limiter (~60 FPS) with coarse sleep + short spin for smooth pacing
        let elapsed = frame_start.elapsed();
        if elapsed < engine::timing::FIXED_DT {
            let remaining = engine::timing::FIXED_DT - elapsed;
            let spin_guard = Duration::from_millis(2);
            if remaining > spin_guard {
                std::thread::sleep(remaining - spin_guard);
            }
            while frame_start.elapsed() < engine::timing::FIXED_DT {
                std::hint::spin_loop();
            }
        }
    }

    Ok(())
}
