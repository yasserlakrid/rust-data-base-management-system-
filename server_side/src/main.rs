static ACTIVE_CONNECTIONS: AtomicUsize = AtomicUsize::new(0);

use std::io::{Read, Write };
use std::net::{TcpListener , TcpStream};
use common::threadpool::ThreadPool ; 
use std::sync::{Arc , Mutex , atomic::{AtomicUsize , Ordering} };
mod requestDecoder ; 
mod  fileHandler ; 
use requestDecoder::{split_startup , split_request , RequestT , DecodeError }; 

use fileHandler::{FileT  , InsertError};

fn istablish_new_file(buf: &[u8] ,  mut file : &Arc<Mutex<Vec<FileT>>> ){
    ACTIVE_CONNECTIONS.fetch_add(1 , Ordering::Relaxed ); 
    println!("creating a new  file");
   
    let startup_message =  split_startup(buf).unwrap() ; 
    let mut binding = file.lock().unwrap();
    binding.push(FileT::open( &startup_message.database , 'N').unwrap())  ; 
    
}

fn performRequest(buf : &[u8] ,mut  stream : & TcpStream ,   new_file : &Arc<Mutex<Vec<FileT>>> )-> Result<i32 , DecodeError>{
   
   let mut binding = new_file.lock().unwrap();
    let mut new_file = binding.get_mut(0).unwrap();
    let request = split_request(buf ,ACTIVE_CONNECTIONS.load(Ordering::Relaxed)  ); 
    let request = match request {
        Ok(request) => request, 
        Err(err) => return Err(err)
    }; 
    let rootValue = new_file.header.root ; 
    match request.typeR {
        RequestT::Insert => {
            match &new_file.insert(request.body , rootValue ) {
                        
                Ok(some) => { stream.write_all(&format!("200 OK {} inserted " , request.body ).as_bytes()) ;} ,
                Err(err) => {match err {
                    InsertError::Full => {
                        stream.write_all("104 Full".as_bytes()) ;
                    } ,
                    InsertError::Duplicate => {
                        stream.write_all("104 Duplicated".as_bytes()) ;
                    }
                } }
            }
          
        }, 
        RequestT::Read => {
           
            stream.write_all( new_file.read(rootValue).as_bytes()) ;
        },
        RequestT::Search => {
           
            stream.write_all(&format!("searching for {} {}" , request.body  , new_file.search(rootValue , request.body )).as_bytes()); 
        }
        _=>{
            println!("request not availbe for now"); 
        }
    }
    Ok(1)
}
fn handleRequest(mut stream : TcpStream , mut file :  Arc<Mutex<Vec<FileT>>>    ){   
  loop{
 let mut buf = [1;1024]; 
    let n = stream.read(&mut buf).unwrap();
    if n == 0 {break;}
    let request = String::from_utf8_lossy(&buf[..n]);
     
    if let Some(c) = buf.get(4) {
        if c == &b'S' {
            istablish_new_file(&buf[..n] , &file ); 
            stream.write_all("new file created".as_bytes()); 
        }else{
            performRequest(&buf[..n] , &stream , &file ); 
        };
    }

    }
   
    
  }

    

fn main() -> std::io::Result<()>{
    let cpt = Arc::new(AtomicUsize::new(0)) ; 
    let mut files = Vec::new(); 
    let mut new_file = FileT::open( "data.bin", 'O') ; 
    match new_file {
        Ok(file) => {
            files.push(file); 
        },
        Err(err) => {

        }
    }
    let mut new_file = Arc::new(Mutex::new(files)) ; 

    let newPool = ThreadPool::new(4 ,  cpt);
    let listner = TcpListener::bind("127.0.0.1:5122").unwrap(); 
    println!("the server is listening at port 5124");
    for stream in listner.incoming() {
        println!("new connection comes "); 
        let mut stream = stream?;
        let mut new_file = Arc::clone(&new_file); 
        newPool.sendtopool(move || {
            handleRequest(stream , new_file);
        }); 
    }
    Ok(())
}

