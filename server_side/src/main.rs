#![allow(warnings)]
use dotenvy::dotenv ;
use std::env; 

static ACTIVE_CONNECTIONS: AtomicUsize = AtomicUsize::new(0);

use common::threadpool::ThreadPool;
use rustls::pki_types::{CertificateDer, PrivateKeyDer, pem::PemObject};
use rustls::{ServerConfig, ServerConnection, StreamOwned};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicUsize, Ordering},
};
mod fileHandler;
mod requestDecoder;
use requestDecoder::{DecodeError, RequestT, split_http_request, split_request, split_startup};

use fileHandler::{FileT, InsertError};

fn istablish_new_file(buf: &[u8], file: &Arc<Mutex<Vec<FileT>>>) {
    ACTIVE_CONNECTIONS.fetch_add(1, Ordering::Relaxed);
    println!("creating a new  file");

    let startup_message = split_startup(buf).unwrap();
    let mut binding = file.lock().unwrap();
    binding.push(FileT::open(&startup_message.database, 'N').unwrap());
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

fn performRequest(
    buf: &[u8],
    stream: &mut impl Write,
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
                writeHttpResponse(
                    &mut *stream,
                    "200 OK",
                    &format!("200 OK {} inserted ", request.body),
                );
            }
            Err(err) => match err {
                InsertError::Full => {
                    writeHttpResponse(&mut *stream, "200 OK", "104 Full");
                }
                InsertError::Duplicate => {
                    writeHttpResponse(&mut *stream, "100 ERR", "104 Duplicated");
                }
            },
        },
        RequestT::Read => {
            let mut message = new_file.read(rootValue) ; 
            message.push_str("e");
            writeHttpResponse(&mut *stream, "200 OK", &message);
        }
        RequestT::Search => {
            let mut i = 0 ; let mut b = Vec::new() ; 
            writeHttpResponse(
                &mut *stream,
                "200 OK",
                &format!(
                    "searching for {} {}",
                    request.body,
                    new_file.searchB(rootValue, request.body , &mut i , &mut b )
                ),
            );
        }
        _ => {
            println!("request not availbe for now");
        }
    }

    Ok(1)
}
fn handleRequest(
    mut stream: StreamOwned<ServerConnection, TcpStream>,
    file: Arc<Mutex<Vec<FileT>>>,
) {
    let mut pending = Vec::new();
    loop {
        let mut buf = [0u8; 4096];
        let n = match stream.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(err) => {
                println!("the error is {}", err);
                break;
            }
        };
        pending.extend_from_slice(&buf[..n]);

        loop {
            // 1. split the HTTP request into header + body
            let request = match split_http_request(&pending) {
                Ok(Some(request)) => request,
                Ok(None) => break,
                Err(err) => {
                    writeHttpResponse(
                        &mut stream,
                        "400 Bad Request",
                        &format!("malformed http request: {:?}", err),
                    );
                    pending.clear();
                    break;
                }
            };
            pending.drain(..request.consumed);

            // 2. only the body is given to the old decoders
            let body = request.body;
            if body.is_empty() {
                writeHttpResponse(&mut stream, "400 Bad Request", "missing request body");
            } else if body.get(4) == Some(&b'S') {
                istablish_new_file(&body, &file);
                writeHttpResponse(&mut stream, "200 OK", "new file created");
            } else if let Err(err) = performRequest(&body, &mut stream, &file) {
                writeHttpResponse(
                    &mut stream,
                    "400 Bad Request",
                    &format!("bad request body: {:?}", err),
                );
            }
        }
    }
}

fn buildTlsConfig() -> Arc<ServerConfig> {
    let cert_path = env::var("TLS_CERT").unwrap_or_else(|_| "cert.pem".to_string());
    let key_path = env::var("TLS_KEY").unwrap_or_else(|_| "key.pem".to_string());

    let certs: Vec<CertificateDer<'static>> = CertificateDer::pem_file_iter(&cert_path)
        .expect("cannot open the TLS certificate")
        .map(|cert| cert.expect("invalid TLS certificate"))
        .collect();
    let key = PrivateKeyDer::from_pem_file(&key_path).expect("cannot load the TLS private key");

    rustls::crypto::ring::default_provider()
        .install_default()
        .ok();

    let config = ServerConfig::builder()
        .with_no_client_auth()
        .with_single_cert(certs, key)
        .expect("invalid TLS certificate / private key pair");

    Arc::new(config)
}



fn main() -> std::io::Result<()> {
    dotenv().ok();

    let host = env::var("HOST")
        .unwrap_or_else(|_| "0.0.0.0".to_string());

    let port = env::var("PORT")
        .unwrap_or_else(|_| "10000".to_string());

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

    let tls_config = buildTlsConfig();
    let newPool = ThreadPool::new(4, cpt);
    let listner = TcpListener::bind(address).unwrap();
    println!("the server is listening at port ");
    for stream in listner.incoming() {
        println!("new connection comes ");
        let stream = stream?;
        let conn = match ServerConnection::new(Arc::clone(&tls_config)) {
            Ok(conn) => conn,
            Err(err) => {
                println!("tls setup failed: {}", err);
                continue;
            }
        };
        let stream = StreamOwned::new(conn, stream);
        let new_file = Arc::clone(&new_file);
        newPool.sendtopool(move || {
            handleRequest(stream, new_file);
            
        });
    }
    Ok(())
}
