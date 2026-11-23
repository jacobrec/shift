use super::{ui, Editor, Env, Outcome};
use game::{GameContext, GameScreen, StartOptions};
use raylib::prelude::*;
use screen_manager::ScreenManager;

pub fn run() {
    let mut opts = StartOptions::from_env().unwrap_or_else(|e| {
        eprintln!("error: {e}\n{}", game::world::USAGE);
        std::process::exit(2);
    });
    if opts.help {
        println!("{}", game::world::USAGE);
        return;
    }
    if opts.season.is_none() {
        opts.season = Some(level_format::Season::Winter);
    }

    let (mut rl, thread) = raylib::init().size(1600, 900).title("Shift Editor").build();
    unsafe {
        raylib::ffi::SetTraceLogLevel(raylib::ffi::TraceLogLevel::LOG_WARNING as i32);
    }
    rl.set_target_fps(60);
    rl.gui_set_style(raylib::consts::GuiControl::DEFAULT, raylib::consts::GuiDefaultProperty::TEXT_SIZE, ui::FONT);

    let mut ctx = GameContext::with_options(&mut rl, &thread, &opts);
    ctx.world_state.has_double_jump = true;
    let initial_screen: Box<dyn screen_manager::Screen<Context = GameContext>> = Box::new(GameScreen::new(&ctx));
    let mut manager = ScreenManager::new(initial_screen, &mut ctx);

    macro_rules! env {
        () => {{
            let GameContext { textures, world_state, .. } = &mut ctx;
            Env { ws: world_state, textures: &*textures }
        }};
    }

    let mut editor = Editor::new(&mut env!());
    let mut in_editor = true;
    rl.set_exit_key(None);

    loop {
        if rl.window_should_close() {
            if !in_editor {
                editor.enter(&mut env!());
                in_editor = true;
                rl.set_exit_key(None);
            }
            if editor.request_quit() {
                break;
            }
        }
        if manager.is_empty() {
            break;
        }

        if in_editor {
            match editor.frame(&mut rl, &thread, &mut env!()) {
                Outcome::Stay => {}
                Outcome::Play => {
                    in_editor = false;
                    rl.set_exit_key(Some(KeyboardKey::KEY_ESCAPE));
                }
                Outcome::Quit => break,
            }
        } else {
            while rl.get_key_pressed().is_some() {}
            while rl.get_char_pressed().is_some() {}
            if rl.is_key_pressed(KeyboardKey::KEY_GRAVE) {
                editor.enter(&mut env!());
                in_editor = true;
                rl.set_exit_key(None);
                continue;
            }
            let dt = rl.get_frame_time();
            ctx.handle_debug_input(&rl);
            ctx.controller.update(&rl);
            manager.update(dt, &mut ctx);
            manager.render(&mut rl, &thread, &ctx);
        }
    }
}
