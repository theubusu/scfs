use binrw::{BinReaderExt, Endian, helpers::until_exclusive};
use crate::util::{read_exact, round_align, string_from_bytes};
use std::io::{Read, Seek, SeekFrom};

use crate::include::*;

pub struct Scfs {
    pub superblock: ScfsSuperBlock,
    pub enc_param: Vec<u8>,
    pub comp_param: Vec<u8>,
}
impl Scfs {
    pub fn open<T: Read + Seek>(reader: &mut T, endian: Endian) -> Result<Self, Box<dyn std::error::Error>> {

        //read superblock
        let superblock: ScfsSuperBlock = reader.read_type(endian)?;

        //check magic value
        if superblock.magic != SCFS_MAGIC {
            return Err("invalid SCFS magic value".into());
        }
        if superblock.version != SCFS_VERSION{
            return Err("unsupported SCFS version".into());
        }
        if superblock.scfs_super_size != SCFS_SUPER_SIZE {
            return Err("invalid SCFS superblock size".into());
        }

        //read enc and comp param, appears directly after superblock
        let enc_param = read_exact(reader, superblock.enc_param_size as usize)?;
        let comp_param = read_exact(reader, superblock.comp_param_size as usize)?;

        //seek to data start
        reader.seek(SeekFrom::Start(superblock.super_total_size.into()))?;

        //  start reading the metadata (inodes)
        if superblock.is_meta_encrypted() {
            return Err("metadata is encrypted".into());
        }

        

        //read the root inode
        let root_ino: CommonInode = reader.read_type(endian)?;

        if root_ino.inode_type() != InodeType::Directory {
            return Err("root inode is not a directory".into());
        }

        let dir_ino: DirectoryInode = reader.read_type(endian)?;
        println!("[root] {:?}", dir_ino);

        Self::run_dir(reader, endian, &dir_ino, "/")?;

        Ok(Scfs {
            superblock,
            enc_param,
            comp_param
        })
    }

    fn run_dir<T: Read + Seek>(reader: &mut T, endian: Endian, ino:&DirectoryInode, path: &str) -> Result<(), Box<dyn std::error::Error>> {
        let ini_pos = reader.stream_position()?;
        reader.seek(SeekFrom::Start(ino.offset.into()))?;

        loop {

            //read common inode header
            let common: CommonInode = reader.read_type(endian)?;
            println!("\n[cmn] ({:?}) {:?} ", common.inode_type(), common);

            let inode: Inode = match common.inode_type() {
                InodeType::RegularFile => {
                    let i_inode: RegularFileInode = reader.read_type(endian)?;
                    println!("[reg] {:?}", i_inode);
                    Inode::RegularFile(i_inode)
                },
                InodeType::Directory => {
                    let i_inode: DirectoryInode = reader.read_type(endian)?;
                    println!("[dir] {:?}", i_inode);
                    Inode::Directory(i_inode)
                },
                InodeType::Symlink => {
                    let i_inode: SymlinkInode = reader.read_type(endian)?;
                    println!("[sym] {:?}", i_inode);
                    Inode::Symlink(i_inode)
                },
                InodeType::CharDevice => {
                    let i_inode: DeviceInode = reader.read_type(endian)?;
                    println!("[chr] {:?}", i_inode);
                    Inode::CharDevice(i_inode)
                },
                InodeType::BlockDevice => {
                    let i_inode: DeviceInode = reader.read_type(endian)?;
                    println!("[blk] {:?}", i_inode);
                    Inode::BlockDevice(i_inode)
                },
                InodeType::FIFO => {
                    let i_inode: SpecialInode = reader.read_type(endian)?;
                    println!("[fif] {:?}", i_inode);
                    Inode::Fifo(i_inode)
                },
                InodeType::Socket => {
                    let i_inode: SpecialInode = reader.read_type(endian)?;
                    println!("[soc] {:?}", i_inode);
                    Inode::Fifo(i_inode)
                },
            };

            //read name
            let pad_name_size = round_align(common.name_len as u64 +1 , 4);
            let name_bytes = read_exact(reader, pad_name_size as usize)?;

            let name = string_from_bytes(&name_bytes);
            let ino_path = if path == "/" {
                format!("/{}", name)
            } else {
                format!("{}/{}", path, name)
            };
            println!("{} [{:?}]", ino_path, common.inode_type());
        
            //symdest
            if let Inode::Symlink(sym) = &inode {
                let algin= round_align(sym.dest_len as u64 , 4)as usize;
                let sym_dest = string_from_bytes(&read_exact(reader, algin)?[..sym.dest_len as usize]);
                println!(" -> {}" ,sym_dest);
            }

            //recurse
            if let Inode::Directory(dir) = &inode { 
                if dir.size != 0 {  //dont run on empty directory
                    Self::run_dir(reader, endian, &dir, &ino_path)?;
                }
            }

            if common.next_ino_offset != -1 {   
                reader.seek(SeekFrom::Start(common.next_ino_offset as u64))?;
            } else { // -1 = end
                break
            }

        };

        //return back
        reader.seek(SeekFrom::Start(ini_pos))?;
        Ok(())

        /* 
        Ok( MInode {
            common,
            inode,
            name,
            total_size: read as usize,
            children: vec![]
        })
        */

    }

}