#![allow(warnings)]

use common::dbconnection::DBconnection;
use std::time::{SystemTime, UNIX_EPOCH};

fn main() -> std::io::Result<()> {
    let dbconnection = DBconnection::new("yasser", "data.bin", "127.0.0.1:5123", 'N').unwrap();

    
    Ok(())
}