#![allow(clippy::missing_transmute_annotations)]

use shared::*;
use std::io::{Write, stdin, stdout};
use tokio::{io::AsyncReadExt, net::TcpStream, sync::mpsc::channel};

#[tokio::main]
async fn main() {
    print!("enter ip of steamdeck (empty defaults to localhost): ");
    stdout().flush().unwrap();
    let mut addr = String::new();
    stdin().read_line(&mut addr).unwrap();
    addr = addr.trim().to_string();
    if addr.is_empty() {
        addr = "127.0.0.1".to_string();
    }

    let addr = format!("{addr}:{PORT}");
    let Ok(mut connection) = TcpStream::connect(&addr).await else {
        eprintln!("ERROR: couldn't connect to server at address '{addr}'");
        return;
    };

    let (ctrlc_tx, mut ctrlc_rx) = channel(64);
    ctrlc::set_handler(move || {
        ctrlc_tx.blocking_send(Packet::Exit).unwrap();
        println!("received ctrl+c");
    })
    .expect("ERROR: couldn't set up ctrl+c handler");

    let Ok(client) = vigem_client::Client::connect() else {
        eprintln!("ERROR: the ViGEm driver is not installed. rdeckpad requires ViGEm to work");
        return;
    };

    let id = vigem_client::TargetId::XBOX360_WIRED;
    let mut target = vigem_client::Xbox360Wired::new(client, id);

    target.plugin().unwrap();
    target.wait_ready().unwrap();

    // buttons:
    //     | UP
    //     | DOWN
    //     | LEFT
    //     | RIGHT
    //     | START
    //     | BACK
    //     | LTHUMB
    //     | RTHUMB
    //     | LB
    //     | RB
    //     | GUIDE
    //     | A
    //     | B
    //     | X
    //     | Y

    let mut gamepad = vigem_client::XGamepad {
        buttons: vigem_client::XButtons!(),
        ..Default::default()
    };

    let mut buf = [0; size_of::<Packet>()];

    loop {
        let message;
        tokio::select! {
            msg = ctrlc_rx.recv() => {
                if let Some(msg) = msg {
                    message = msg;
                } else {
                    break;
                }
            }
            result = connection.read_exact(&mut buf) => {
                if result.is_err() || result.is_ok_and(|a| a != size_of::<Packet>()) {
                    println!("client disconnected, exiting.");
                    break;
                }
                message = unsafe {std::mem::transmute(buf)};
            }
        };

        println!("message!");
        match message {
            Packet::Heartbeat => {}
            Packet::Exit => {
                println!("exiting!");
                break;
            }
            Packet::UpdateButtonState(buttons) => {
                gamepad.buttons.raw = buttons;
            }
            Packet::UpdateStickState(is_left_stick, x, y) => {
                let (stick_x, stick_y) = if is_left_stick {
                    (&mut gamepad.thumb_lx, &mut gamepad.thumb_ly)
                } else {
                    (&mut gamepad.thumb_rx, &mut gamepad.thumb_ry)
                };

                *stick_x = x;
                *stick_y = y;
            }
            Packet::UpdateTriggerState(is_left_trigger, value) => {
                if is_left_trigger {
                    gamepad.left_trigger = value;
                } else {
                    gamepad.right_trigger = value;
                }
            }
            Packet::CloseFrontend => panic!(), // impossible
        }
        let _ = target.update(&gamepad);
    }
}
