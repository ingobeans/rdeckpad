#[path = "../utils.rs"]
mod utils;

use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, BufReader},
    net::TcpListener,
    sync::mpsc::channel,
};

use crate::utils::*;

#[tokio::main]
async fn main() {
    let Ok(stream) = TcpListener::bind(format!("0.0.0.0:{PORT}")).await else {
        eprintln!("ERROR: couldn't open socket at 0.0.0.0:{PORT}");
        return;
    };
    println!("waiting for client to connect...");
    let (mut connection, _addr) = stream.accept().await.unwrap();
    println!("client connected!");

    let (ctrlc_tx, mut ctrlc_rx) = channel(64);
    ctrlc::set_handler(move || {
        let _ = ctrlc_tx.blocking_send(Message::Exit).unwrap();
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

    let mut buf = [0; size_of::<Message>()];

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
                if result.is_err() || result.is_ok_and(|a| a != size_of::<Message>()) {
                    println!("client disconnected, exiting.");
                    break;
                }
                message = unsafe {std::mem::transmute(buf)};
            }
        };

        println!("received message!");
        match message {
            Message::Pass => {}
            Message::Exit => {
                println!("exiting!");
                break;
            }
            Message::UpdateButtonState(buttons) => {
                gamepad.buttons.raw = buttons;
            }
            Message::UpdateStickState(is_left_stick, x, y) => {
                let stick_x = if is_left_stick {
                    &mut gamepad.thumb_lx
                } else {
                    &mut gamepad.thumb_rx
                };

                let stick_y = if is_left_stick {
                    &mut gamepad.thumb_ly
                } else {
                    &mut gamepad.thumb_ry
                };

                *stick_x = x;
                *stick_y = y;
            }
            Message::UpdateTriggerState(is_left_trigger, value) => {
                if is_left_trigger {
                    gamepad.left_trigger = value;
                } else {
                    gamepad.right_trigger = value;
                }
            }
        }
        let _ = target.update(&gamepad);
    }
}
