use raylib::prelude::*;
use std::fmt::Debug;

pub enum ScreenCommand<Ctx> {
    None,

    Push(Box<dyn Screen<Context = Ctx>>),

    Pop,

    Replace(Box<dyn Screen<Context = Ctx>>),

    Reset(Box<dyn Screen<Context = Ctx>>),
}

pub trait Screen {
    type Context;

    fn on_resume(&mut self, _ctx: &mut Self::Context) {
    }

    fn on_pause(&mut self, _ctx: &mut Self::Context) {
    }

    fn update(&mut self, dt: f32, ctx: &mut Self::Context) -> ScreenCommand<Self::Context>;

    fn render(&mut self, rl: &mut RaylibHandle, thread: &RaylibThread, ctx: &Self::Context);
}

pub struct ScreenManager<Ctx> {
    stack: Vec<Box<dyn Screen<Context = Ctx>>>,
    pub clear_color: Color,
}

impl<Ctx> ScreenManager<Ctx> {
    pub fn new(initial_screen: Box<dyn Screen<Context = Ctx>>, ctx: &mut Ctx) -> Self {
        let mut manager = Self {
            stack: Vec::new(),
            clear_color: Color::RAYWHITE,
        };
        manager.push_screen(initial_screen, ctx);
        manager
    }

    pub fn depth(&self) -> usize {
        self.stack.len()
    }

    pub fn is_empty(&self) -> bool {
        self.stack.is_empty()
    }

    pub fn update(&mut self, dt: f32, ctx: &mut Ctx) {
        if self.stack.is_empty() {
            return;
        }

        let command = self.stack.last_mut().unwrap().update(dt, ctx);
        self.handle_command(command, ctx);
    }

    pub fn render(&mut self, rl: &mut RaylibHandle, thread: &RaylibThread, ctx: &Ctx) {
        if let Some(screen) = self.stack.last_mut() {
            screen.render(rl, thread, ctx);
        }
    }

    pub fn render_all(&mut self, rl: &mut RaylibHandle, thread: &RaylibThread, ctx: &Ctx) {
        for screen in self.stack.iter_mut() {
            screen.render(rl, thread, ctx);
        }
    }

    fn handle_command(&mut self, command: ScreenCommand<Ctx>, ctx: &mut Ctx) {
        match command {
            ScreenCommand::None => {}

            ScreenCommand::Push(screen) => {
                if let Some(current) = self.stack.last_mut() {
                    current.on_pause(ctx);
                }
                self.push_screen(screen, ctx);
            }

            ScreenCommand::Pop => {
                self.pop_screen(ctx);
            }

            ScreenCommand::Replace(screen) => {
                self.pop_screen(ctx);
                self.push_screen(screen, ctx);
            }

            ScreenCommand::Reset(screen) => {
                while !self.stack.is_empty() {
                    self.pop_screen(ctx);
                }
                self.push_screen(screen, ctx);
            }
        }
    }

    fn push_screen(&mut self, mut screen: Box<dyn Screen<Context = Ctx>>, ctx: &mut Ctx) {
        screen.on_resume(ctx);
        self.stack.push(screen);
    }

    fn pop_screen(&mut self, ctx: &mut Ctx) {
        if let Some(mut screen) = self.stack.pop() {
            screen.on_pause(ctx);

            if let Some(resumed_screen) = self.stack.last_mut() {
                resumed_screen.on_resume(ctx);
            }
        }
    }

    pub fn len(&self) -> usize {
        self.stack.len()
    }
}

impl<Ctx> Debug for ScreenManager<Ctx> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ScreenManager")
            .field("depth", &self.stack.len())
            .finish()
    }
}
