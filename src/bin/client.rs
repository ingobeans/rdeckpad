use macroquad::prelude::*;

fn window_config() -> Conf {
    Conf {
        window_title: "rdeckpad client".to_string(),
        window_width: 1280,
        window_height: 800,
        ..Default::default()
    }
}

#[macroquad::main(window_config)]
async fn main() {
    loop {
        clear_background(BLACK);
        draw_text("not connected", 470.0, 400.0, 64.0, WHITE);
        next_frame().await;
    }
}
