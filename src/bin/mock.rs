#[path = "../utils.rs"]
mod utils;

use std::{
    io::{Write, stdin, stdout},
    net::TcpListener,
};
use vigem_client::XButtons;

use crate::utils::*;

fn main() {
    let Ok(stream) = TcpListener::bind(format!("0.0.0.0:{PORT}")) else {
        eprintln!("ERROR: couldn't open socket at 0.0.0.0:{PORT}");
        return;
    };
    println!("waiting for desktop client to connect...");
    let (mut connection, _addr) = stream.accept().unwrap();
    println!("desktop client connected!");

    print!("press enter to start test sequence (10s).");
    stdout().flush().unwrap();
    let _ = stdin().read_line(&mut String::new());

    let mut last_button_state: u16 = 9999;

    let start = std::time::Instant::now();
    loop {
        let elapsed = start.elapsed().as_secs_f64();

        if elapsed >= 10.0 {
            break;
        }

        let buf: [u8; size_of::<Message>()] = unsafe {
            std::mem::transmute(Message::UpdateStickState(
                true,
                -(elapsed.sin() * 30000.0) as i16,
                (elapsed.cos() * 30000.0) as i16,
            ))
        };
        connection.write_all(&buf).unwrap();

        let buf: [u8; size_of::<Message>()] = unsafe {
            std::mem::transmute(Message::UpdateStickState(
                false,
                (elapsed.cos() * 30000.0) as i16,
                (elapsed.sin() * 30000.0) as i16,
            ))
        };
        connection.write_all(&buf).unwrap();

        let buf: [u8; size_of::<Message>()] = unsafe {
            std::mem::transmute(Message::UpdateTriggerState(
                true,
                ((((elapsed * 1.5).cos() * 127.0) as i32) + 127) as u8,
            ))
        };
        connection.write_all(&buf).unwrap();

        let buf: [u8; size_of::<Message>()] = unsafe {
            std::mem::transmute(Message::UpdateTriggerState(
                false,
                ((((elapsed * 1.5).sin() * 127.0) as i32) + 127) as u8,
            ))
        };
        connection.write_all(&buf).unwrap();

        let mut button_state = 0;
        if ((elapsed * 2.0) as u8).is_multiple_of(2) {
            button_state = XButtons::A | XButtons::B;
        }
        if last_button_state != button_state {
            let buf: [u8; size_of::<Message>()] =
                unsafe { std::mem::transmute(Message::UpdateButtonState(button_state)) };
            connection.write_all(&buf).unwrap();
            last_button_state = button_state;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}
