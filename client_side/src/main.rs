use std::net::{TcpListener  , TcpStream}; 
use std::io::{Write , Read}; 
use std::thread ;

use common::threadpool::ThreadPool;
use common::dbconnection::DBconnection; 
//the request format is like this 
// request code  number of elements list of elements 
// the requests codes are (S : Search , R : Read , I : insert ) 

fn main() ->std::io::Result<()> {
    let dbconnection = DBconnection::new( "yasser" , "data.bin", "127.0.0.1:5122" , 'o' ).unwrap();
  
    dbconnection.send("I 1 120");
    dbconnection.send("S 1 120");
   
  let mut res = dbconnection.get();
        println!("the full response is \n{}" ,  String::from_utf8_lossy(&res)); 

    Ok(())
}
