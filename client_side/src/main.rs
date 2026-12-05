#![allow(warnings)]

use common::dbconnection::DBconnection;
//the request format is like this
// request code  number of elements list of elements
// the requests codes are (S : Search , R : Read , I : insert )
fn main() -> std::io::Result<()> {
    let dbconnection = DBconnection::new("yasser", "data.bin", "127.0.0.1:5122", 'N').unwrap();
    for i in 1 .. 5 {
        dbconnection.send(&format!("I 1 {}" , i ) );
        let mut  res = dbconnection.get();
        println!("the response is {}" , String::from_utf8_lossy(&res)); 
    }


    dbconnection.send(&format!("R") );
     let mut  res = dbconnection.get();
    let mut last = res.last().unwrap(); 
    let mut tree = {
        while *last != b'e' {
            dbconnection.send(&format!("R") );
            res.append(&mut dbconnection.get()) ;
            last =  res.last().unwrap(); 
        }
        res 

    };
        
    println!("the full tree is {}" , String::from_utf8_lossy(&tree)); 
    
 
    Ok(())
}
