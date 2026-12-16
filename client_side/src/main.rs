#![allow(warnings)]

use common::dbconnection::DBconnection;
use common::threadpool::ThreadPool;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc, Mutex,
};

use dotenvy::dotenv ;
use std::env ; 


enum Request {
    Insert { length: i32, value: i32 },
    Search { length: i32, value: i32 },
    Read,
}

fn writeHttpResponse(stream: &mut impl Write, status: &str, body: &str) {
    let response = format!(
        "HTTP/1.1 {}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: keep-alive\r\n\r\n{}",
        status,
        body.len(),
        body
    );
    let _ = stream.write_all(response.as_bytes());
    let _ = stream.flush();
}

impl Request {
    fn decode(line: &str) -> Option<Self> {
        let mut parts = line.split_whitespace();
        match parts.next()? {
            "I" | "i" => Some(Request::Insert {
                length: parts.next()?.parse().ok()?,
                value: parts.next()?.parse().ok()?,
            }),
            "S" | "s" => Some(Request::Search {
                length: parts.next()?.parse().ok()?,
                value: parts.next()?.parse().ok()?,
            }),
            "R" | "r" => Some(Request::Read),
            _ => None,
        }
    }

    fn to_query(&self) -> String {
        match self {
            Request::Insert { length, value } => format!("I {} {}", length, value),
            Request::Search { length, value } => format!("S {} {}", length, value),
            Request::Read => "R".to_string(),
        }
    }
}

fn handle_client(mut stream: TcpStream, db: Arc<Mutex<DBconnection>>) {
    let mut pending = Vec::new();
    let mut buf = [0u8; 1024];
  
    let db = db.lock().unwrap();

    println!("new client connected: {}", stream.peer_addr().unwrap());
    writeHttpResponse(&mut stream, "200 OK", "server connected");
        
    loop {
        
            let n = match stream.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(_) => break,
        };
        pending.extend_from_slice(&buf[..n]);

        while let Some(end) = pending.iter().position(|&b| b == b'\n') {
           
            let line = pending.drain(..=end).collect::<Vec<u8>>();
            let line = String::from_utf8_lossy(&line);
            let line = line.trim();
            
            if line.is_empty() {
                continue;
            }
             
            let request = match Request::decode(line) {
                Some(request) => request,
                None => {
                    println!("start err recieving requests {}" , line );
                    let _ = writeHttpResponse(&mut stream , "101 ERR" , "invalid request");
                    continue;
                }
            };
            

            println!("received request: {}", request.to_query());
            
            db.send(&request.to_query());
            
            let response =  db.get()  ; 
                println!("sent response: {}", response);
                writeHttpResponse(&mut stream, "200 OK", &response);
           
        }
    }
}

fn main() -> std::io::Result<()> {

    dotenv().ok(); 

    let host = env::var("HOST")
        .unwrap_or_else(|_| "0.0.0.0".to_string());

    let port = env::var("PORT")
        .unwrap_or_else(|_| "10001".to_string());

    let CLIENT_ADDRESS = &format!("{}:{}", host, port);

  
    let DB_ADDRESS = env::var("DB_ADDRESS")
        .unwrap_or_else(|_| "0.0.0.0.10000".to_string());


    let listener = TcpListener::bind(CLIENT_ADDRESS)?;
    println!("the client server is listening at {}", CLIENT_ADDRESS);
    
    let db = DBconnection::new("yasser", "data.bin", "rust-data-base-management-system.onrender.com:443", 'O');
    let db = match db {
        Some(db) => db,
        None => {
            println!("cannot connect to the db at {}", DB_ADDRESS);
            return Ok(());
        }
    };
   
   
    let db = Arc::new(Mutex::new(db));

    let operations = Arc::new(AtomicUsize::new(0));
    let pool = ThreadPool::new(4, operations);

    for stream in listener.incoming() {
     
        let mut stream = match stream {
            Ok(stream) => stream,
            Err(err) => {
                println!("connection failed: {}", err);
                continue;
            }
        };
        
        let db = Arc::clone(&db);
        pool.sendtopool(move || handle_client(stream, db));
    }
    Ok(())
}
