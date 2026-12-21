#[path = "../utils.rs"]
mod utils;

use std::io::{Write, stdin, stdout};
use tokio::{io::AsyncWriteExt, net::TcpStream};
use vigem_client::XButtons;

use crate::utils::*;

#[tokio::main]
async fn main() {
    print!("enter ip of server (empty defaults to localhost): ");
    stdout().flush().unwrap();
    let mut addr = String::new();
    stdin().read_line(&mut addr).unwrap();
    if addr.trim().is_empty() {
        addr = "127.0.0.1".to_string();
    }

    let addr = format!("{addr}:{PORT}");
    let Ok(mut connection) = TcpStream::connect(&addr).await else {
        eprintln!("ERROR: couldn't connect to server at address '{addr}'");
        return;
    };

    println!("connected to server!");

    print!("press enter to send test button state packet.");
    stdout().flush().unwrap();
    let _ = stdin().read_line(&mut String::new());

    let buf: [u8; size_of::<Message>()] =
        unsafe { std::mem::transmute(Message::UpdateButtonState(XButtons::A | XButtons::B)) };
    connection.write_all(&buf).await.unwrap();

    print!("press enter to exit.");
    stdout().flush().unwrap();
    let _ = stdin().read_line(&mut String::new());
}
