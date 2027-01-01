use std::error::Error;

use gamepads::{Gamepad, GamepadId};
use local_ip_address::local_ip;
use macroquad::prelude::*;
use shared::*;
use tokio::{
    net::TcpListener,
    sync::mpsc::{Receiver, Sender, channel},
};

fn window_config() -> Conf {
    Conf {
        window_title: "rdeckpad client".to_string(),
        window_width: 1280,
        window_height: 800,
        ..Default::default()
    }
}

async fn run_frontend(mut rx: Receiver<String>) {
    let mut message = "...".to_string();
    let mut gamepads = gamepads::Gamepads::new();
    let mut button_state;

    loop {
        if let Ok(msg) = rx.try_recv() {
            message = msg;
        }
        clear_background(BLACK);

        gamepads.poll();

        // read gamepad
        if let Some(gamepad) = gamepads.all().nth(0) {
            button_state = get_button_state(&gamepad);

            draw_text(
                format!("[button state: {}]", button_state),
                16.0,
                32.0,
                32.0,
                WHITE,
            );
        } else {
            draw_text(
                format!("[gamepad couldn't be read]"),
                16.0,
                32.0,
                32.0,
                WHITE,
            );
        }

        // get size of text
        let mut font_size = 64.0;
        // find a font size that fits entire text on the screen
        let size = loop {
            let size = draw_multiline_text(&message, 0.0, 0.0, font_size, None, BLACK);
            if size.width > 1280.0 {
                font_size /= 2.0;
            } else {
                break size;
            }
            if font_size <= 1.0 {
                break size;
            }
        };
        let width = size.width.min(1280.0);
        // draw text centered based on size
        draw_multiline_text(
            &message,
            (1280.0 - width) / 2.0,
            (800.0 - size.height) / 2.0,
            font_size,
            None,
            WHITE,
        );
        next_frame().await;
    }
}

async fn run_networking(tx: Sender<String>) -> Result<(), Box<dyn Error>> {
    let stream = match TcpListener::bind(format!("0.0.0.0:{PORT}")).await {
        Ok(stream) => stream,
        Err(e) => {
            tx.send(format!(
                "ERROR: couldn't open socket at 0.0.0.0:{PORT}\n{e:?}"
            ))
            .await?;
            return Ok(());
        }
    };

    let ip = match local_ip() {
        Ok(ip) => ip,
        Err(e) => {
            tx.send(format!(
                "ERROR: couldn't retrieve local ip. \nis the device not connected to a network?\n{e:?}"
            ))
            .await?;
            return Ok(());
        }
    };

    tx.send(format!(
        "IP: {ip}\n\nwaiting for desktop client to connect."
    ))
    .await?;

    let (mut connection, addr) = match stream.accept().await {
        Ok(v) => v,
        Err(e) => {
            tx.send(format!("ERROR: couldn't accept request.\n{e:?}"))
                .await?;
            return Ok(());
        }
    };

    tx.send(format!("Connected to {:?}", addr.ip())).await?;

    Ok(())
}

#[tokio::main]
async fn main() {
    let (tx, rx) = channel(1024);

    // spawn frontend thread
    let handle =
        std::thread::spawn(|| macroquad::Window::from_config(window_config(), run_frontend(rx)));

    run_networking(tx).await.unwrap();

    handle.join().unwrap();
}

fn get_button_state(gamepad: &Gamepad) -> u16 {
    let mut state = 0;
    let action_button_map = [
        (gamepads::Button::ActionDown, SharedButtons::A),
        (gamepads::Button::ActionRight, SharedButtons::B),
        (gamepads::Button::ActionLeft, SharedButtons::X),
        (gamepads::Button::ActionUp, SharedButtons::Y),
        (gamepads::Button::FrontLeftUpper, SharedButtons::LB),
        (gamepads::Button::FrontRightUpper, SharedButtons::RB),
        // (gamepads::Button::FrontLeftLower, SharedButtons::),
        // (gamepads::Button::FrontRightLower, SharedButtons::),
        // (gamepads::Button::LeftCenterCluster, SharedButtons::),
        (gamepads::Button::RightCenterCluster, SharedButtons::START),
        // (gamepads::Button::LeftStick, SharedButtons::),
        // (gamepads::Button::RightStick, SharedButtons::),
        (gamepads::Button::DPadUp, SharedButtons::UP),
        (gamepads::Button::DPadDown, SharedButtons::DOWN),
        (gamepads::Button::DPadLeft, SharedButtons::LEFT),
        (gamepads::Button::DPadRight, SharedButtons::RIGHT),
        (gamepads::Button::Mode, SharedButtons::GUIDE),
    ];
    for (action, button) in action_button_map {
        if gamepad.is_currently_pressed(action) {
            state |= button;
        }
    }
    state
}
