use std::{
    error::Error,
    task::{Context, Waker},
    time::Instant,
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

enum FrontendState {
    Text(String),
    SetConnected(bool),
}

async fn run_frontend(mut message_rx: Receiver<FrontendState>, packet_tx: Sender<Packet>) {
    let mut message = "...".to_string();
    let mut gamepads = gamepads::Gamepads::new();
    let mut connected = false;

    let ip_text = match local_ip() {
        Ok(ip) => ip.to_string(),
        Err(_) => "[couldn't get local IP]".to_string(),
    };

    let mut button_state = 0;
    let mut left_stick = (0.0, 0.0);
    let mut right_stick = (0.0, 0.0);
    let mut left_trigger = 0.0;
    let mut right_trigger = 0.0;

    let mut last_heartbeat = Instant::now();

    loop {
        if let Ok(msg) = message_rx.try_recv() {
            match msg {
                FrontendState::Text(text) => {
                    message = text;
                }
                FrontendState::SetConnected(value) => {
                    connected = value;
                }
            }
        }
        clear_background(BLACK);

        if connected {
            if last_heartbeat.elapsed().as_secs() > 1 {
                last_heartbeat = Instant::now();
                packet_tx.send(Packet::Heartbeat).await.unwrap();
            }
        }

        draw_circle(32.0, 32.0, 16.0, if connected { LIME } else { GRAY });
        draw_text(
            if connected {
                "connected"
            } else {
                "not connected"
            },
            56.0,
            40.0,
            32.0,
            GRAY,
        );

        gamepads.poll();

        // read gamepad
        let gamepad_text = if let Some(gamepad) = gamepads.all().next() {
            let old_state = button_state;
            button_state = get_button_state(&gamepad);

            // if button state changed (and we're connected to a desktop client), send a packet
            if old_state != button_state && connected {
                packet_tx
                    .send(Packet::UpdateButtonState(button_state))
                    .await
                    .unwrap();
            }

            check_stick_change(true, &mut left_stick, &gamepad, &packet_tx).await;
            check_stick_change(false, &mut right_stick, &gamepad, &packet_tx).await;

            check_trigger_change(true, &mut left_trigger, &gamepad, &packet_tx).await;
            check_trigger_change(false, &mut right_trigger, &gamepad, &packet_tx).await;

            format!(
                "[button state: {:016b}, left trigger: {left_trigger:?}]",
                button_state
            )
        } else {
            "[gamepad couldn't be read]".to_string()
        };
        draw_text(gamepad_text, 16.0, 84.0, 32.0, WHITE);

        // show ip
        draw_text(&ip_text, 16.0, screen_height() - 20.0, 32.0, WHITE);

        // get size of text
        let mut font_size = 64.0;
        // find a font size that fits entire text on the screen
        let size = loop {
            let size = draw_multiline_text(&message, 9999.0, 0.0, font_size, None, BLACK);
            if size.width > screen_width() {
                font_size /= 2.0;
            } else {
                break size;
            }
            if font_size <= 1.0 {
                break size;
            }
        };
        let width = size.width.min(screen_width());
        // draw text centered based on size
        draw_multiline_text(
            &message,
            (screen_width() - width) / 2.0,
            (screen_height() - size.height) / 2.0,
            font_size,
            None,
            WHITE,
        );
        next_frame().await;
    }
}

async fn run_networking(
    msg_tx: Sender<FrontendState>,
    mut packet_rx: Receiver<Packet>,
) -> Result<(), Box<dyn Error>> {
    let stream = match TcpListener::bind(format!("0.0.0.0:{PORT}")).await {
        Ok(stream) => stream,
        Err(e) => {
            msg_tx
                .send(FrontendState::Text(format!(
                    "ERROR: couldn't open socket at 0.0.0.0:{PORT}\n{e:?}"
                )))
                .await?;
            return Ok(());
        }
    };

    msg_tx
        .send(FrontendState::Text(
            "waiting for desktop client to connect.".to_string(),
        ))
        .await?;

    'connection_loop: loop {
        msg_tx.send(FrontendState::SetConnected(false)).await?;

        // listen for connection, but stop if the CloseFrontend packet is received

        // create closure for listening for close packet
        let close_packet_listen = async {
            loop {
                match packet_rx.recv().await {
                    None | Some(Packet::CloseFrontend) => {
                        return ();
                    }
                    _ => {
                        continue;
                    }
                }
            }
        };

        // select to listen either for connection or the close packet
        let accepted_stream = tokio::select! {
            v = stream.accept() => {Some(v)},
            _ = close_packet_listen => {None},
        };
        let Some(accepted_stream) = accepted_stream else {
            return Ok(());
        };

        let (mut connection, addr) = match accepted_stream {
            Ok(v) => v,
            Err(e) => {
                msg_tx
                    .send(FrontendState::Text(format!(
                        "failed connecting to desktop client\ncouldn't accept request.\n{e:?}"
                    )))
                    .await?;
                continue 'connection_loop;
            }
        };
        msg_tx.send(FrontendState::SetConnected(true)).await?;

        msg_tx
            .send(FrontendState::Text(format!("Connected to {:?}", addr.ip())))
            .await?;

        // empty old packet queue
        while packet_rx.try_recv().is_ok() {}

        // listen for packets to send from the frontend thread
        while let Some(packet) = packet_rx.recv().await {
            if let Packet::CloseFrontend = packet {
                // special case, close frontend
                return Ok(());
            }

            let buf: [u8; size_of::<Packet>()] = unsafe { std::mem::transmute(packet) };
            if let Err(e) = connection.write_all(&buf).await {
                // if error when sending packet, either client has disconnected or something has gone seriously wrong.
                // either way, drop the connection, clear pending connections, and open up for a new connection.

                // clear old pending connections
                while stream
                    .poll_accept(&mut Context::from_waker(Waker::noop()))
                    .is_ready()
                {}

                if [
                    std::io::ErrorKind::BrokenPipe,
                    std::io::ErrorKind::ConnectionAborted,
                ]
                .contains(&e.kind())
                {
                    // desktop client has disconnected regularly.
                    msg_tx
                        .send(FrontendState::Text(
                            "desktop client disconnected.\nwaiting for new client to connect."
                                .to_string(),
                        ))
                        .await?;
                } else {
                    // unknown error has occured!
                    msg_tx
                        .send(FrontendState::Text(format!(
                            "desktop connection was broken, error:\n{e:?}\nwaiting for new client to connect."
                        )))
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
    let handle = std::thread::spawn(move || {
        macroquad::Window::from_config(window_config(), run_frontend(msg_rx, packet_tx.clone()));
        // send packet to the networking thread
        let _ = packet_tx.blocking_send(Packet::CloseFrontend);
    });

    run_networking(msg_tx, packet_rx).await.unwrap();

    handle.join().unwrap();
}

async fn check_trigger_change(
    is_left: bool,
    trigger: &mut f32,
    gamepad: &Gamepad,
    packet_tx: &Sender<Packet>,
) {
    let old_value = *trigger;
    *trigger = if is_left {
        gamepad.left_trigger()
    } else {
        gamepad.right_trigger()
    };
    if old_value != *trigger {
        packet_tx
            .send(Packet::UpdateTriggerState(
                is_left,
                (*trigger * 255.0) as u8,
            ))
            .await
            .unwrap();
    }
}

async fn check_stick_change(
    is_left: bool,
    stick: &mut (f32, f32),
    gamepad: &Gamepad,
    packet_tx: &Sender<Packet>,
) {
    let old_stick = *stick;
    *stick = if is_left {
        gamepad.left_stick()
    } else {
        gamepad.right_stick()
    };
    if old_stick != *stick {
        packet_tx
            .send(Packet::UpdateStickState(
                is_left,
                (stick.0 * 32767.0) as i16,
                (stick.1 * 32767.0) as i16,
            ))
            .await
            .unwrap();
    }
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
