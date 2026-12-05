use std::fs::{File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};

static B: usize = 5;
static HEADER_SIZE: usize = 12;
static BLOCK_SIZE: usize = 8 * B + 8;
pub struct Header {
    pub root: i32,
    pub nbRec: i32,
    pub lastBlock: i32,
}
pub struct FileT {
    pub fileptr: File,
    pub header: Header,
}
pub struct Block {
    pub degree: i32,
    pub values: [i32; B],
    pub childs: [i32; B + 1],
}
impl FileT {
    fn read_block(&mut self, nb: usize) -> Result<Block, io::Error> {
        self.fileptr.rewind();
        self.fileptr.seek(SeekFrom::Start(HEADER_SIZE as u64))?; // to move pass the header 
        let offset = i64::try_from(nb * BLOCK_SIZE).map_err(|_| {
            std::io::Error::new(std::io::ErrorKind::InvalidInput, "Offset too large")
        })?;

        self.fileptr.seek(SeekFrom::Current(offset))?;

        let degree = {
            let mut buf = [0u8; 4];
            self.fileptr.read_exact(&mut buf);
            i32::from_le_bytes(buf)
        };

        let mut values = [-1i32; B];
        for value in values.iter_mut() {
            let mut buf = [0u8; 4];
            self.fileptr.read_exact(&mut buf);
            *value = i32::from_le_bytes(buf);
        }
        let mut childs = [-1i32; B + 1];
        for value in childs.iter_mut() {
            let mut buf = [0u8; 4];
            self.fileptr.read_exact(&mut buf);
            *value = i32::from_le_bytes(buf);
        }
        Ok(Block {
            degree,
            values,
            childs,
        })
    }
    fn write_block(&mut self, block: &Block, nb: usize) -> Result<i32, io::Error> {
        self.fileptr.seek(SeekFrom::Start(HEADER_SIZE as u64))?; // to move pass the header 
        let offset = i64::try_from(nb * BLOCK_SIZE).map_err(|_| {
            std::io::Error::new(std::io::ErrorKind::InvalidInput, "Offset too large")
        })?;

        self.fileptr.seek(SeekFrom::Current(offset))?;

        self.fileptr.write_all(&block.degree.to_le_bytes())?;
        for value in block.values.iter() {
            self.fileptr.write_all(&value.to_le_bytes())?;
        }
        for value in block.childs.iter() {
            self.fileptr.write_all(&value.to_le_bytes())?;
        }

        Ok(1)
    }

    pub fn open(name: &str, mode: char) -> Result<Self, io::Error> {
        let f = if mode == 'N' {
            OpenOptions::new()
                .read(true)
                .write(true)
                .create(true)
                .open(name)
        } else {
            OpenOptions::new()
                .read(true)
                .write(true)
                .create(false)
                .open(name)
        };
        let mut newfile = f?;
        let header = if mode == 'N' {
            let h = Header {
                root: 0,
                nbRec: 0,
                lastBlock: 0,
            };

            newfile.write_all(&h.root.to_le_bytes()).unwrap();
            newfile.write_all(&h.nbRec.to_le_bytes()).unwrap();
            newfile.write_all(&h.lastBlock.to_le_bytes()).unwrap();

            h
        } else {
            let mut rootBin = [0u8; 4];
            let mut nbRecBin = [0u8; 4];
            let mut lastBlockBin = [0u8; 4];
            newfile.read_exact(&mut rootBin).unwrap();
            newfile.read_exact(&mut nbRecBin).unwrap();
            newfile.read_exact(&mut lastBlockBin).unwrap();

            println!(
                "the file openned has {} blocks ",
                i32::from_le_bytes(lastBlockBin)
            );

            Header {
                root: i32::from_le_bytes(rootBin),
                nbRec: i32::from_le_bytes(nbRecBin),
                lastBlock: i32::from_le_bytes(lastBlockBin),
            }
        };
        let mut filet = FileT {
            fileptr: newfile,
            header,
        };

        //initialize the first block
        if mode == 'N' || mode == 'n' {
            let firstBlock = Block {
                degree: 0,
                values: [-1i32; B],
                childs: [-1i32; B + 1],
            };
            filet.write_block(&firstBlock, 0);
        }

        Ok(filet)
    }
}
#[derive(Debug, PartialEq)]
pub enum InsertError {
    Full,      // no free slot left (in a B-tree: time to split)
    Duplicate, // key already present
}

/// Inserts `key` into the sorted prefix `values[..n]`.
/// Returns the index where it was inserted.
fn insert_in_array(values: &mut [i32], n: usize, key: i32) -> Result<usize, InsertError> {
    if n >= values.len() {
        return Err(InsertError::Full);
    }

    match values[..n].binary_search(&key) {
        Ok(_) => Err(InsertError::Duplicate),
        Err(pos) => {
            values.copy_within(pos..n, pos + 1); // shift right (like memmove)
            values[pos] = key;
            Ok(pos)
        }
    }
}
fn insert_in_array_overflow(values: &mut [i32], n: usize, key: i32) -> Result<Option<i32>, InsertError> {
    let cap = values.len();
    debug_assert!(n <= cap);

    let pos = match values[..n].binary_search(&key) {
        Ok(_) => return Err(InsertError::Duplicate),
        Err(pos) => pos,
    };

    if n < cap {
        // room available: shift right and insert
        values.copy_within(pos..n, pos + 1);
        values[pos] = key;
        Ok(None)
    } else if pos == cap {
        // full, and key is larger than everything: key itself overflows
        Ok(Some(key))
    } else {
        // full: the last value is pushed out, then shift right and insert
        let overflow = values[cap - 1];
        values.copy_within(pos..cap - 1, pos + 1);
        values[pos] = key;
        Ok(Some(overflow))
    }
}
impl FileT {
    pub fn append_new_block(&mut self) {
        let firstBlock = Block {
            degree: 0,
            values: [-1i32; B],
            childs: [-1i32; B + 1],
        };

        self.write_block(&firstBlock, (self.header.lastBlock + 1) as usize);
        self.header.lastBlock += 1;

        self.fileptr.rewind();
        self.fileptr
            .write_all(&self.header.root.to_le_bytes())
            .unwrap();
        self.fileptr
            .write_all(&self.header.nbRec.to_le_bytes())
            .unwrap();
        self.fileptr
            .write_all(&self.header.lastBlock.to_le_bytes())
            .unwrap();
    }
    pub fn insert(&mut self, key: i32, root: i32) -> Result<i32, InsertError> {
        let mut rootBlock = self.read_block(root as usize).unwrap();
       
        if rootBlock.degree < B as i32 {
            match insert_in_array(&mut rootBlock.values, rootBlock.degree as usize, key) {
                Ok(_some) => {
                    rootBlock.degree += 1;
                    self.write_block(&rootBlock, root as usize);
                    Ok(1)
                }

                Err(_err) => Err(InsertError::Duplicate),
            }
        } else {
            if key < rootBlock.values[0] {
                if rootBlock.childs[0] == -1 {
                    self.append_new_block();
                    rootBlock.childs[0] = self.header.lastBlock;
                    self.write_block(&rootBlock, root as usize);
                }
                self.insert(key, rootBlock.childs[0])
            } else if key > rootBlock.values[B - 1] {
                if rootBlock.childs[B] == -1 {
                    self.append_new_block();
                    rootBlock.childs[B] = self.header.lastBlock;
                    self.write_block(&rootBlock, root as usize);
                }
                self.insert(key, rootBlock.childs[B])
            } else {
                let mut ij = Ok(1);
                for i in 0..rootBlock.values.len() - 1 {
                    if rootBlock.values[i] < key && rootBlock.values[i + 1] > key {
                        if rootBlock.childs[i] == -1 {
                            self.append_new_block();
                            rootBlock.childs[i] = self.header.lastBlock;
                            self.write_block(&rootBlock, root as usize);
                        };
                        ij = self.insert(key, rootBlock.childs[i]);
                    }
                }
                ij
            }
        }
    }
    pub fn read(&mut self, root: i32) -> String {
        let mut message = String::new();
        let root = self.read_block(root as usize).unwrap();

        if root.degree != 0 {
            if root.childs[0] != -1 {
                message.push_str(&self.read(root.childs[0]));
            }

            println!("{:?}", &root.values[..(root.degree) as usize]);
            message.push_str(&format!("{:?}\n", &root.values[..(root.degree) as usize]));

            for i in 1..=(root.degree) {
                if root.childs[i as usize] != -1 {
                    message.push_str(&self.read(root.childs[i as usize]));
                }
            }
        }

        message
    }

    pub fn search(&mut self, rootI: i32, key: i32 ) -> bool {
        let root = self.read_block(rootI as usize).unwrap();

        if root.degree > 0 && rootI != -1 {
            let mut result = false;
            if root.values[0] > key {
                if root.childs[0] == -1 {
                    return false;
                }
                result = self.search(root.childs[0], key);
            }
            if root.values[(root.degree - 1) as usize] < key {
                if root.childs[(root.degree) as usize] == -1 {
                    return false;
                }
                result = self.search(root.childs[(root.degree) as usize], key);
            }
            for i in 0..=(root.degree - 1) {
                if root.values[i as usize] == key {
                    result = true;
                }
                if i > 0
                    && i < root.degree - 1
                    && root.values[i as usize] < key
                    && root.values[(i + 1) as usize] > key
                {
                    if root.childs[(i) as usize] == -1 {
                        return false;
                    }
                    result = self.search(root.childs[(i) as usize], key);
                }
            }
            result
        } else {
            false
        }
    }
    pub fn searchB(&mut self, rootI: i32, key: i32  , block : &mut i32  ) -> bool {
        let root = self.read_block(rootI as usize).unwrap();

        if root.degree > 0 && rootI != -1 {
            let mut result = false;
            if root.values[0] > key {
                if root.childs[0] == -1 {
                    return false;
                }
                result = self.search(root.childs[0], key);
            }
            if root.values[(root.degree - 1) as usize] < key {
                if root.childs[(root.degree) as usize] == -1 {
                    return false;
                }
                result = self.search(root.childs[(root.degree) as usize], key);
            }
            for i in 0..=(root.degree - 1) {
                if root.values[i as usize] == key {
                    result = true;
                    *block = rootI ; 
                }
                if i > 0
                    && i < root.degree - 1
                    && root.values[i as usize] < key
                    && root.values[(i + 1) as usize] > key
                {
                    if root.childs[(i) as usize] == -1 {
                        return false;
                    }
                    result = self.search(root.childs[(i) as usize], key);
                }
            }
            result
        } else {
            false
        }
    }
    pub fn insertB(&mut self , rootI : i32 , key : i32 )  -> Result<i32, InsertError> {
        let mut insertingIndex = 0 ; 

        if !self.searchB(rootI , key , &mut insertingIndex) {
            let mut insertingBlock = self.read_block(insertingIndex as usize );
            match insertingBlock {
                Ok(mut blockI) => {
                    if blockI.degree < B as i32 { // the block is not full insert directly 
                        match insert_in_array(&mut blockI.values, blockI.degree as usize, key) {
                            Ok(_some) => {
                                blockI.degree += 1;
                                self.write_block(&blockI, blockI.degree as usize);
                                println!("inserting in an empty block "); 
                            }
                            Err(_err) => {},
                        }
                        return  Ok(1) ; 
                    } else{ // the block is full split to two blocks and insert 
                        self.append_new_block();
                        let newBlockI = self.header.lastBlock as usize; 
                        let mut newBlock = self.read_block(newBlockI ).unwrap(); 
                        
                        match insert_in_array_overflow(&mut blockI.values ,  blockI.degree as usize , key) {
                            Ok(integer ) => {
                                match integer {
                                    Some(i) => {
                                    //i is the largest key 
                                    let mid = (blockI.degree / 2 + 1 )as usize ; 
                                    
                                    for i in mid ..(blockI.degree as usize) {
                                        newBlock.values[i - mid] = blockI.values[i] ;
                                        blockI.values[i] = -1 ; 
                                    }
                                    self.write_block(&blockI , insertingIndex as usize );
                                    self.write_block(&newBlock , newBlockI);
                                    
                                    return self.insertB(rootI  ,blockI.values[(blockI.degree / 2 ) as usize ] ); 

                                    },
                                    None => {
                                        return Err(InsertError::Full); 
                                    }
                                }
                            },
                            Err(err)=> {
                                return Err(InsertError::Duplicate); 
                            }
                        }
                    };

                   

                }, 
                Err(_err) => {
                 return Err(InsertError::Duplicate); 
                }
            }
        }else{
             return Err(InsertError::Duplicate); 
        }
    }
}   
    
//  1. Search x,
//  If v already exists , Goto 4. (End)
//  Else, Let P be the last visited node (it is obviously a leaf)
//  2. If ( P is not full )
//  Insert x in P (using internal shifts) and Goto 4. (End)

//  3. Else // If P is full, we must split P into two node :
//  
//  Allocate a new node ⇒ Q
//  P : will contain the first half,
//  Q : will contain the second half

//  Let m be the middle value that separates the 2 halves
//  // m must be now inserted in the parent of P ...
//  x ←m ; P ← parent_of_P ; If (P == null ), P← AllocateNewRoot
//  Goto 2.
//  
//  4. // End
    