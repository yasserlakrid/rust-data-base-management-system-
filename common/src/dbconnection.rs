#![allow(warnings)]

use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};

use std::thread;
pub struct DBconnection {
    sender: mpsc::Sender<String>,
    receiver: Arc<Mutex<mpsc::Receiver<Vec<u8>>>>,
    connection: Arc<Mutex<TcpStream>>,
}
fn buil_start_up(user: &str, db: &str) -> Vec<u8> {
    let mut message = Vec::new();
    message.extend_from_slice(b"S");

    message.extend_from_slice(b"user\0");
    message.extend_from_slice(user.as_bytes());
    message.push(0);

    message.extend_from_slice(b"database\0");
    message.extend_from_slice(db.as_bytes());
    message.push(0);

    message.push(0); // final parameter-list terminator

    let length = 4 + message.len();

    let mut request = Vec::new();

    request.extend_from_slice(&(length as i32).to_be_bytes());
    request.extend_from_slice(&message);

    request
}

fn build_query(query: &str) -> Vec<u8> {
    let mut message = Vec::new();

    message.extend_from_slice(query.as_bytes());

    message
}
impl DBconnection {
    pub fn new(user: &str, db: &str, address: &str, mode: char) -> Option<Self> {
        //put here the address of the files management program
        let connection = TcpStream::connect(address);

        let mut connection = match connection {
            Ok(connection) => connection,
            Err(error) => {
            println!("Connection failed: {}", error);
            println!("Error kind: {:?}", error.kind());
            return None ; 
            }
        };
        if mode == 'N' || mode == 'n' {
            let startupmessage = buil_start_up(user, db);
            println!(
                "the start up message from the client is {}",
                String::from_utf8_lossy(&startupmessage)
            );
            connection.write_all(&startupmessage);
            //for emptying the query from the startup response and be ready for the next read / write
            let mut buf = [0; 1024];
            let _n = connection.read(&mut buf).unwrap();
        }

        let (req_sender, req_receiver) = mpsc::channel::<String>();
        let (response_send, response_rec) = mpsc::channel::<Vec<u8>>();

        let connection = Arc::new(Mutex::new(connection));
        let response_rec = Arc::new(Mutex::new(response_rec));
        let connectionArc = Arc::clone(&connection);
        thread::spawn(move || {
            loop {
                let query = {
                    let query = req_receiver.recv();

                    match query {
                        Ok(query) => query,
                        Err(_err) => continue,
                    }
                };

                let mut connection = connectionArc.lock().unwrap();

                match connection.write_all(query.as_bytes()) {
                    Ok(_some) => {}
                    Err(_err) => {}
                };

                let is_read = matches!(
                    query.trim_start().chars().next(),
                    Some('R') | Some('r')
                );
                let mut response = Vec::new();
                let mut buf = [0u8; 1024];

                loop {
                    let n = match connection.read(&mut buf) {
                        Ok(0) => break,
                        Ok(n) => n,
                        Err(_) => break,
                    };
                    response.extend_from_slice(&buf[..n]);
                    if !is_read || response.last() == Some(&b'e') {
                        break;
                    }
                }

                response_send
                    .send(response)
                    .expect("faild response sending ");
            }
        });
        let connection = Arc::clone(&connection);
        let response_rec = Arc::clone(&response_rec);
        Some(DBconnection {
            sender: req_sender,
            receiver: response_rec,
            connection,
        })
    }
    pub fn send(&self, query: &str) {
        let sender = &self.sender;
        sender
            .send(query.to_string())
            .expect("thread pool workers have stopped");
    }
    pub fn get(&self) -> String {
        let response = self.receiver.lock().unwrap().recv().unwrap();
        String::from_utf8_lossy(&response).to_string()
    }
}
