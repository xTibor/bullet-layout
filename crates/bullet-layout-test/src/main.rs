use std::cell::RefCell;
use std::error::Error;
use std::rc::Rc;

use sdl3::event::Event;
use sdl3::keyboard::Keycode;
use sdl3::pixels::Color;
use sdl3::rect::Rect;
use sdl3::video::SwapInterval;

use rand::Rng;

use bullet_layout::{Direction, LayoutContainer, LayoutDensity, LayoutRequest, SpeedAdjustment, VerticalAlignment};

// - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - -

const WIDTH: usize = 1280;
const HEIGHT: usize = 720;

fn main() -> Result<(), Box<dyn Error>> {
    let sdl_context = sdl3::init()?;
    let video_subsystem = sdl_context.video()?;
    let window = video_subsystem
        .window("bullet-layout-test", WIDTH as u32, HEIGHT as u32)
        .position_centered()
        .build()?;

    let mut container = LayoutContainer::builder()
        .size(WIDTH as isize, HEIGHT as isize)
        .vertical_spacing(0)
        .horizontal_spacing(10)
        .layout_density(LayoutDensity::Dense)
        .vertical_alignment(VerticalAlignment::Random)
        //.speed_adjustment(SpeedAdjustment::Exponential { factor: 500.0 })
        .priority_class_count(10)
        .build()?;

    container.request(
        LayoutRequest::builder()
            .size(720, 720)
            .frame_duration(300)
            .priority(1)
            .contents(Color::WHITE)
            .build()?,
    )?;

    for i in 0..=1000 {
        container.request(
            LayoutRequest::builder()
                .width(10 + rand::rng().random_range(0..400) as isize)
                .height(32 + rand::rng().random_range(0..32) as isize)
                .frame_duration(150 + rand::rng().random_range(-30..30) as isize)
                .priority(1)
                .direction([Direction::RightToLeft, Direction::LeftToRight][i % 2])
                //.vertical_alignment([VerticalAlignment::FromBottom, VerticalAlignment::FromTop][i % 2])
                .contents(
                    [
                        Color::RED,
                        Color::GREEN,
                        Color::BLUE,
                        Color::CYAN,
                        Color::MAGENTA,
                        Color::YELLOW,
                    ][(i % 6) as usize],
                )
                .build()?,
        )?;
    }

    for i in 0..=50 {
        container.request(
            LayoutRequest::builder()
                .size(100, 100)
                .frame_duration(60 + (i % 10) * 5)
                .priority(1)
                .contents(Color::BLUE)
                .build()?,
        )?;
    }

    container.request(
        LayoutRequest::builder()
            .size(720, 720)
            .frame_duration(60)
            .priority(1)
            .contents(Color::GRAY)
            .build()?,
    )?;

    let mut canvas = window.into_canvas();
    video_subsystem.gl_set_swap_interval(SwapInterval::VSync)?;

    let mut event_pump = sdl_context.event_pump()?;

    let test_counter = Rc::new(RefCell::new(0));

    loop {
        for event in event_pump.poll_iter() {
            match event {
                Event::Quit { .. } => return Ok(()),

                Event::KeyDown {
                    keycode: Some(keycode), ..
                } => match keycode {
                    Keycode::Space => {
                        container.request(
                            LayoutRequest::builder()
                                .size(480, 480)
                                .frame_duration(300)
                                .priority(0)
                                .contents(Color::GREEN)
                                .on_started(Box::new({
                                    let test_counter = test_counter.clone();
                                    move |contents| {
                                        *test_counter.borrow_mut() += 1;
                                        println!("START {contents:?} {test_counter:?}");
                                    }
                                }))
                                .on_finished(Box::new({
                                    let test_counter = test_counter.clone();
                                    move |contents| {
                                        *test_counter.borrow_mut() -= 1;
                                        println!("FINISH {contents:?} {test_counter:?}");
                                    }
                                }))
                                .speed_adjustment(SpeedAdjustment::None)
                                .build()?,
                        )?;
                    }
                    Keycode::A => container.resume_requests(),
                    Keycode::S => container.suspend_requests(),
                    Keycode::D => container.clear_layout(),
                    Keycode::F => container.clear_requests(),
                    _ => {}
                },
                _ => {}
            }
        }

        container.tick();

        canvas.set_draw_color(Color::BLACK);
        canvas.clear();

        for (x, y, width, height, contents) in container.iter() {
            canvas.set_draw_color(*contents);
            let rect = Rect::new(x as i32, y as i32, width as u32, height as u32);
            canvas.fill_rect(rect)?;
        }

        canvas.present();
    }
}
