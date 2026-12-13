#![allow(warnings)]
use dotenvy::dotenv ;
use std::env; 

static ACTIVE_CONNECTIONS: AtomicUsize = AtomicUsize::new(0);

use common::threadpool::ThreadPool;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicUsize, Ordering},
};
mod fileHandler;
mod requestDecoder;
use requestDecoder::{DecodeError, RequestT, split_request, split_startup};

use fileHandler::{FileT, InsertError};

fn istablish_new_file(buf: &[u8], file: &Arc<Mutex<Vec<FileT>>>) {
    ACTIVE_CONNECTIONS.fetch_add(1, Ordering::Relaxed);
    println!("creating a new  file");

    let startup_message = split_startup(buf).unwrap();
    let mut binding = file.lock().unwrap();
    binding.push(FileT::open(&startup_message.database, 'N').unwrap());
}

fn performRequest(
    buf: &[u8],
    mut stream: &TcpStream,
    new_file: &Arc<Mutex<Vec<FileT>>>,
) -> Result<i32, DecodeError> {
    let mut binding = new_file.lock().unwrap();
    let new_file = binding.get_mut(0).unwrap();
    let request = split_request(buf, ACTIVE_CONNECTIONS.load(Ordering::Relaxed));
    let request = request?;
    let rootValue = new_file.header.root;
    match request.typeR {
        RequestT::Insert => match &new_file.insertB(request.body) {
            Ok(_some) => {
               
                stream.write_all(format!("200 OK {} inserted ", request.body).as_bytes());
                
            }
            Err(err) => match err {
                InsertError::Full => {
                    stream.write_all("104 Full".as_bytes());
                }
                InsertError::Duplicate => {
                    stream.write_all("104 Duplicated".as_bytes());
                }
            },
        },
        RequestT::Read => {
            let mut message = new_file.read(rootValue) ; 
            message.push_str("e");
            stream.write_all(message.as_bytes());
        }
        RequestT::Search => {
            let mut i = 0 ; let mut b = Vec::new() ; 
            stream.write_all(
                format!(
                    "searching for {} {}",
                    request.body,
                    new_file.searchB(rootValue, request.body , &mut i , &mut b )
                )
                .as_bytes(),
            );
        }
        _ => {
            println!("request not availbe for now");
        }
    }

    Ok(1)
}
fn handleRequest(mut stream: TcpStream, file: Arc<Mutex<Vec<FileT>>>) {
    loop {
        let mut buf = [1; 1024];
        let n = stream.read(&mut buf);
        let n = match n {
            Ok(n) => n,
            Err(err) => {
                println!("the error is {}", err);
                0
            }
        };
        if n == 0 {
            break;
        }
        let _request = String::from_utf8_lossy(&buf[..n]);

        if let Some(c) = buf.get(4) {
            if c == &b'S' {
                istablish_new_file(&buf[..n], &file);
                stream.write_all("new file created".as_bytes());
            } else {
                performRequest(&buf[..n], &stream, &file);
            };
        }
    }
}



fn main() -> std::io::Result<()> {
    dotenv().ok();
    let HOST : &str = &env::var("HOST").unwrap() ;
    let PORT : &str = &env::var("PORT").unwrap() ;

    let host = env::var("HOST")
        .unwrap_or_else(|_| "127.0.0.1".to_string());

    let port = env::var("PORT")
        .unwrap_or_else(|_| "5124".to_string());

    let address = format!("{}:{}", host, port);

    let cpt = Arc::new(AtomicUsize::new(0));
    let mut files = Vec::new();
    let new_file = FileT::open("data.bin", 'O');
    match new_file {
        Ok(file) => {
            files.push(file);
        }
        Err(_err) => {}
    }
    let new_file = Arc::new(Mutex::new(files));

    let newPool = ThreadPool::new(4, cpt);
    let listner = TcpListener::bind(address).unwrap();
    println!("the server is listening at port ");
    for stream in listner.incoming() {
        println!("new connection comes ");
        let stream = stream?;
        let new_file = Arc::clone(&new_file);
        newPool.sendtopool(move || {
            handleRequest(stream, new_file);
            
        });
    }
    Ok(())
}
