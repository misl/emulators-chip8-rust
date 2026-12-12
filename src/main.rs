use crate::emulator::Chip8;

pub mod emulator;
pub mod display;
pub mod instructions;

use std::fs::File;
use std::io::Read;
use std::env;

use sdl2::event::Event;
use sdl2::keyboard::Keycode;
use sdl2::pixels::Color;
use sdl2::rect::Rect;
use sdl2::render::Canvas;
use sdl2::video::Window;

const SCALE: u32 = 15;
const TICKS_PER_FRAME: usize = 10;

fn draw_screen(emulator: &Chip8, canvas: &mut Canvas<Window>) {
    // Clear canvas as black
    canvas.set_draw_color(Color::RGB(0, 0, 0));
    // canvas.clear();

    let screen_buf = emulator.display.screen;

    for (y, row) in screen_buf.iter().enumerate() {
        for (x, pixel) in row.iter().enumerate() {
            // Determine color based of value of (x,y) position
            let mut color = Color::BLACK;
            if *pixel {
                color = Color::RED;
            } 
            canvas.set_draw_color(color);

            // Draw a rectangle at (x,y), scaled up by our SCALE value
            let rect = Rect::new((SCALE * x as u32) as i32, (SCALE * y as u32) as i32, SCALE, SCALE);
            canvas.fill_rect(rect).unwrap();            
        }
    }
    canvas.present();
}

fn main() {
    let args: Vec<_> = env::args().collect();
    if args.len() != 2 {
        println!("Usage: cargo run path/to/game");
        return;
    }
    
    let mut emulator: Chip8 = emulator::Chip8::new();

    let window_width: u32 = (emulator.display.width as u32) * SCALE;
    let window_height: u32 = (emulator.display.height as u32) * SCALE;
    
    // Setup SDL
    let sdl_context = sdl2::init().unwrap();
    let video_subsystem = sdl_context.video().unwrap();
    let window = video_subsystem
        .window("Chip-8 Emulator", window_width, window_height)
        .position_centered()
        .opengl()
        .build()
        .unwrap();

    let mut canvas = window.into_canvas().present_vsync().build().unwrap();
    canvas.clear();
    canvas.present();

    let mut event_pump = sdl_context.event_pump().unwrap();

    let mut rom = File::open(&args[1]).expect("Unable to open file");
    let mut buffer = Vec::new();

    rom.read_to_end(&mut buffer).unwrap();
    emulator.load(&buffer);

    'gameloop: loop {
        for evt in event_pump.poll_iter() {
            match evt {
                Event::Quit{..} | Event::KeyDown{keycode: Some(Keycode::Escape), ..}=> {
                    break 'gameloop;
                },
                Event::KeyDown{keycode: Some(key), ..} => {
                    if let Some(k) = key2btn(key) {
                        emulator.keypress(k, true);
                    }
                },
                Event::KeyUp{keycode: Some(key), ..} => {
                    if let Some(k) = key2btn(key) {
                        emulator.keypress(k, false);
                    }
                },
                _ => ()
            }
        }

        for _ in 0..TICKS_PER_FRAME {
            emulator.tick();
        }
        emulator.tick_timers();
        draw_screen(&emulator, &mut canvas);
    }
}

fn key2btn(key: Keycode) -> Option<usize> {
    match key {
        Keycode::Num1 =>    Some(0x1),
        Keycode::Num2 =>    Some(0x2),
        Keycode::Num3 =>    Some(0x3),
        Keycode::Num4 =>    Some(0xC),
        Keycode::Q =>       Some(0x4),
        Keycode::W =>       Some(0x5),
        Keycode::E =>       Some(0x6),
        Keycode::R =>       Some(0xD),
        Keycode::A =>       Some(0x7),
        Keycode::S =>       Some(0x8),
        Keycode::D =>       Some(0x9),
        Keycode::F =>       Some(0xE),
        Keycode::Z =>       Some(0xA),
        Keycode::X =>       Some(0x0),
        Keycode::C =>       Some(0xB),
        Keycode::V =>       Some(0xF),
        _ =>                None,
    }
}