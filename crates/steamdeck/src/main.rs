use std::{
    error::Error,
    task::{Context, Waker},
};

use gamepads::Gamepad;
use local_ip_address::local_ip;
use macroquad::prelude::*;
use shared::*;
use tokio::{
    io::AsyncWriteExt,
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

async fn run_frontend(mut message_rx: Receiver<String>, packet_tx: Sender<Message>) {
    let mut message = "...".to_string();
    let mut gamepads = gamepads::Gamepads::new();
    let mut button_state = 0;

    loop {
        if let Ok(msg) = message_rx.try_recv() {
            message = msg;
        }
        clear_background(BLACK);

        gamepads.poll();

        // read gamepad
        if let Some(gamepad) = gamepads.all().nth(0) {
            let old_state = button_state;
            button_state = get_button_state(&gamepad);
            if old_state != button_state {
                packet_tx
                    .send(Message::UpdateButtonState(button_state))
                    .await
                    .unwrap();
            }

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

async fn run_networking(
    msg_tx: Sender<String>,
    mut packet_rx: Receiver<Message>,
) -> Result<(), Box<dyn Error>> {
    let stream = match TcpListener::bind(format!("0.0.0.0:{PORT}")).await {
        Ok(stream) => stream,
        Err(e) => {
            msg_tx
                .send(format!(
                    "ERROR: couldn't open socket at 0.0.0.0:{PORT}\n{e:?}"
                ))
                .await?;
            return Ok(());
        }
    };

    let ip = match local_ip() {
        Ok(ip) => ip,
        Err(e) => {
            msg_tx.send(format!(
                "ERROR: couldn't retrieve local ip. \nis the device not connected to a network?\n{e:?}"
            ))
            .await?;
            return Ok(());
        }
    };

    msg_tx
        .send(format!(
            "IP: {ip}\n\nwaiting for desktop client to connect."
        ))
        .await?;

    'connection_loop: loop {
        let (mut connection, addr) = match stream.accept().await {
            Ok(v) => v,
            Err(e) => {
                msg_tx
                    .send(format!("ERROR: couldn't accept request.\n{e:?}"))
                    .await?;
                return Ok(());
            }
        };

        msg_tx.send(format!("Connected to {:?}", addr.ip())).await?;

        // empty old packet queue
        while let Ok(_) = packet_rx.try_recv() {}

        // listen for packets to send from the frontend thread
        while let Some(packet) = packet_rx.recv().await {
            let buf: [u8; size_of::<Message>()] = unsafe { std::mem::transmute(packet) };
            if let Err(e) = connection.write_all(&buf).await {
                // if error when sending packet, either client has disconnected or something has gone seriously wrong.
                // either way, drop the connection, clear pending connections, and open up for a new connection.

                // clear old pending connections
                while stream
                    .poll_accept(&mut Context::from_waker(Waker::noop()))
                    .is_ready()
                {}

                if e.kind() == std::io::ErrorKind::BrokenPipe {
                    // desktop client has disconnected regularly.
                    msg_tx
                        .send(format!(
                            "IP: {ip}\n\ndesktop client disconnected.\nwaiting for new client to connect."
                        ))
                        .await?;
                } else {
                    // unknown error has occured!
                    msg_tx
                        .send(format!(
                            "IP: {ip}\n\ndesktop connection was broken, error:\n{e:?}\nwaiting for new client to connect."
                        ))
                        .await?;
                }
                continue 'connection_loop;
            }
        }
    }
}

#[tokio::main]
async fn main() {
    let (msg_tx, msg_rx) = channel(1024);
    let (packet_tx, packet_rx) = channel(1024);

    // spawn frontend thread
    let handle = std::thread::spawn(|| {
        macroquad::Window::from_config(window_config(), run_frontend(msg_rx, packet_tx))
    });

    run_networking(msg_tx, packet_rx).await.unwrap();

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
