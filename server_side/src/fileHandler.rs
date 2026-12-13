use std::fs::{File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
 use std::error::Error;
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
fn insert_in_array_childs(childs: &mut [i32; B + 1], count: usize, new_child: i32, pos: usize) {
    assert!(pos <= count, "pos must be in 0..=count");
    let mut count = count ; 
    if count == B +1 {
        count -= 1 ; 
    }
    // move childs[pos .. count] to childs[pos+1 .. count+1]
    childs.copy_within(pos..count, pos + 1);
    childs[pos] = new_child;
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

           
            message.push_str(&format!("{:?}\n", &root.values[..(root.degree) as usize]));

            for i in 1..=(root.degree) {
                
                if root.childs[i as usize] != -1 {
                    message.push_str(&self.read(root.childs[i as usize]));
                }
            }
        }

        message
    }
  

    pub fn search(&mut self, root_i: i32, key: i32) -> bool {
        let mut current = root_i;

        while current != -1 {
            let block = match self.read_block(current as usize) {
                Ok(b) => b,
                Err(_) => return false,
            };
            let degree = block.degree as usize;

            match block.values[..degree].binary_search(&key) {
                Ok(_) => return true,                  // found in this block
                Err(pos) => current = block.childs[pos], // go down to the child where the key would be
            }
        }
        false // reached a -1 child: not in the tree
}
   pub fn searchB(&mut self, rootI: i32, key: i32, leaf: &mut i32, parents: &mut Vec<i32>) -> bool {
    let mut current = rootI;
    while current != -1 {
        *leaf = current;
        let block = match self.read_block(current as usize) {
            Ok(b) => b,
            Err(_) => return false,
        };
        let degree = block.degree as usize;
        match block.values[..degree].binary_search(&key) {
            Ok(_) => return true,
            Err(pos) => {
                let next = block.childs[pos];
                if next == -1 { break; }      // current is the leaf
                parents.push(current);        // push only ancestors
                current = next;
            }
        }
    }
    false
}

pub fn insertB(&mut self, key: i32) -> Result<i32, InsertError> {
    let mut blockNumber = -1;
    let mut parents = vec![-1];              
    let root = self.header.root;
    if !self.searchB(root, key, &mut blockNumber, &mut parents) {
        return self.insertInblock(key, -1, -1, &mut blockNumber, &mut parents);
    }
    Err(InsertError::Duplicate)
}
pub fn insertInblock(&mut self , key : i32 ,  leftChild : i32 , rightChild : i32 , blockNumber :&mut i32  , parents : &mut Vec<i32> ) -> Result<i32 , InsertError>{
        let mut insertingBlock = self.read_block(*blockNumber as usize); 
        match insertingBlock {
            Ok(mut insertingBlock) => {
                if insertingBlock.degree < B as i32 {
                   
                    match insert_in_array(&mut insertingBlock.values, insertingBlock.degree as usize, key) {
                        Ok(index) => {
                            insertingBlock.childs[index as usize ] = leftChild ; 
                            insertingBlock.childs[(index + 1) as usize ] = rightChild ; 
                            insertingBlock.degree += 1 ; 
                            self.write_block(&insertingBlock, *blockNumber as usize); 
                          
                            return Ok(index as i32) ; 

                        },
                        Err(err) => {
                            return Err(err) ; 
                        } 
                    }
                    
                }else{
                   
                     match insert_in_array_overflow(&mut insertingBlock.values ,  insertingBlock.degree as usize , key ) {
                                Ok(integer ) => {
                                    match integer {
                                        Some(int) => {
                                        self.append_new_block(); //creating new block 
                                        let mut newinsertingBlock = self.header.lastBlock as usize; 
                                        let mut newBlock = self.read_block(newinsertingBlock).unwrap(); 
                                        
                                        let mid = (insertingBlock.degree / 2 )as usize ; 
                                        let midValue = insertingBlock.values[mid]; 
                                        insertingBlock.values[mid] = -1 ;//deleting the value from the block to insert it into its parent 
                                        //int is the largest key 
                                        let degree = (insertingBlock.degree as usize);
                                        for i in mid + 1   ..=degree {
                                            if i != degree {
                                                newBlock.values[i - mid - 1  ] = insertingBlock.values[i] ;
                                                newBlock.degree += 1 ; 
                                                insertingBlock.values[i] = -1  ; 
                                                insertingBlock.degree -= 1  ; 
                                            }

                                            newBlock.childs[i - mid - 1  ] = insertingBlock.childs[i] ;
                                            insertingBlock.childs[i] = -1  ; 
                                            
                                        }
                                        
                                        //this is of the middle value 
                                        insertingBlock.degree -= 1 ; 
                                        newBlock.values[newBlock.degree as usize ] = int ;
                                        newBlock.degree +=1 ;

                                       

                                        self.write_block(&insertingBlock , *blockNumber as usize );
                                        self.write_block(&newBlock , newinsertingBlock);
                                        
                                       

                                        //at this point new block has a half the insertingBlock has the other half 
                                        //i will check the parent and insert on it on both cases 

                                        let leftChild =*blockNumber  as i32  ; 
                                        let rightChild = newinsertingBlock   as i32 ;

                                        //here i should pop the parents stack
                                        let mut parent = parents.pop().unwrap_or(-1);

                                        if parent == -1 {

                                            self.append_new_block(); //creating new block 
                                            parent = self.header.lastBlock ; 
                                            self.header.root = parent; 


                                        }

                                        let res = self.insertInblock( midValue ,  leftChild , rightChild , &mut parent , parents) ;
                                        return res ; 
                                        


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
                    
                }
            }, 
            Err(err) => {
                return Err(InsertError::Duplicate); 
            }
        }
    }
    pub fn findInorder(&mut self , mut index :  usize   , parents: &mut Vec<i32> , deletingBlock : &Block , blockNumber : i32 ) -> Result<i32 , io::Error> {
    let mut lc = -1 ; 
    let mut lcBlock = self.read_block(self.header.root as usize ); 
    let mut number = blockNumber  as usize ; 
    while deletingBlock.childs[index] != -1 {//not a leaf 
        lc = deletingBlock.childs[index];
        parents.push(number as i32 ); 
        number = index ;
        lcBlock = self.read_block(lc as usize ); 
        index = 0 ; //now we look for the smallest value 
    }

    return Ok(( number as i32))  ;

}
pub fn deleteInBlock(&mut self , blockNumber : &mut i32 , parents : &mut Vec<i32> , key : i32 )-> Result<i32 , InsertError> {
    let mut deletingBlock = self.read_block(*blockNumber as usize ).unwrap(); 
    
    let mut index = 0 ; 
    for i in 0..B{  
        if deletingBlock.childs[i] == key {
            index = i ;
            break ;
        }
    }
    index += index +1 ;
        //next inorder is starting at block index + 1 btw 
        if deletingBlock.childs[0] != -1 {
            let mut index = index as usize ; 
            let mut inorder = self.findInorder(index , parents , &deletingBlock , *blockNumber ).unwrap(); //return the number of the inorder block 
            let mut inorderBlock = self.read_block(inorder as usize ).unwrap(); 
            deletingBlock.values[index] = inorderBlock.values[0];//replace with the first value in the inorder block

            return self.deleteInBlock(&mut inorder , parents , inorderBlock.values[0] )  ; //deleting the first value in the inorder block
        }else{
            Self::deleteInArray(&mut deletingBlock.values , &mut (deletingBlock.degree as usize ), (index -1 ) as usize  ).unwrap();

        }
    return Ok(1); 


}
fn deleteInArray(arr: &mut [i32; B], len: &mut usize, index: usize) -> Option<i32> {
    if index >= *len {
        return None;
    }
    let removed = arr[index];
    arr.copy_within(index + 1..*len, index); // shift left
    *len -= 1;
    Some(removed)
}
pub fn delete(&mut self, key: i32)-> Result<i32 , InsertError>{
    let mut blockNumber = -1 ; 
    let mut parents = Vec::new(); 
    if self.searchB(self.header.root, key, &mut blockNumber, &mut parents) {
        return self.deleteInBlock( &mut blockNumber, &mut parents , key );
    }
    return Err(InsertError::Duplicate); 
}




}
