#![allow(warnings)]

use common::dbconnection::DBconnection;
use std::time::{SystemTime, UNIX_EPOCH};

// the request format is like this
// request code  number of elements  list of elements
// the request codes are (S : Search , R : Read , I : Insert )
fn main() -> std::io::Result<()> {
    let dbconnection = DBconnection::new("yasser", "data.bin", "127.0.0.1:5122", 'N').unwrap();

    const COUNT: i32 = 10_000;

    // 1. the values 1..=10000
    let mut values: Vec<i32> = (1..=COUNT).collect();

    // 2. a small random number generator (xorshift), seeded from the clock
    let mut state = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos() as u64
        | 1; // must not be 0
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };

    // 3. shuffle them (Fisher-Yates)
    for i in (1..values.len()).rev() {
        let j = (next() % (i as u64 + 1)) as usize;
        values.swap(i, j);
    }

    // 4. insert them in the shuffled order
    let mut failures = 0;
    for (n, v) in values.iter().enumerate() {
        dbconnection.send(&format!("I 1 {}", v));
        let res = dbconnection.get();
        let text = String::from_utf8_lossy(&res);

        // adjust this check to whatever your server returns on failure
        if text.to_lowercase().contains("err") {
            failures += 1;
            println!("insert #{} (value {}) failed: {}", n + 1, v, text);
        }

        if (n + 1) % 1000 == 0 {
            println!("inserted {} / {} values", n + 1, COUNT);
        }
    }
    println!("done, {} failures", failures);

    // 5. read the whole tree back
    dbconnection.send("R");
    let res = dbconnection.get();
    println!("the tree:\n{}", String::from_utf8_lossy(&res));

    Ok(())
}