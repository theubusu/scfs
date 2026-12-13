use binrw::{BinReaderExt, Endian};
use crate::util::{read_exact, round_align, string_from_bytes};
use std::io::{Cursor, Read, Seek, SeekFrom};

use crate::include::*;
use crate::plugin::*;

pub struct Scfs {
    endian: Endian,

    pub superblock: ScfsSuperBlock,
    pub root_inode: MInode,

    pub enc_param: Vec<u8>,

    pub comp_param: Vec<u8>,
    pub ucomp_plugin: ScfsUcompPlugin,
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

        let mut ucomp_plugin: Option<ScfsUcompPlugin> = None;

        //load ucomp plugin
        for plugin in get_ucomp_plugins() {
            if (plugin.chk_id)(superblock.comp_plugin_id) {
                if let Ok(_) = (plugin.chk_compparam)(&comp_param) {
                    ucomp_plugin = Some(plugin);
                } else {
                    return Err("invalid compparam for compression plugin".into());
                }
            }
        };
        let ucomp_plugin = if let Some(_ucomp_plugin) = ucomp_plugin {
            _ucomp_plugin
        } else {
            return Err("compression plugin is not supported".into());
        };

        //seek to data start
        reader.seek(SeekFrom::Start(superblock.super_total_size.into()))?;

        //  start reading the metadata (inodes)
        if superblock.is_meta_encrypted() {
            return Err("metadata is encrypted".into());
        }

        //read the root inode
        let root_cmn: CommonInode = reader.read_type(endian)?;
        if root_cmn.inode_type() != InodeType::Directory {
            return Err("root inode is not a directory".into());
        }

        let root_dir: DirectoryInode = reader.read_type(endian)?;
        println!("[root] {:?}", root_dir);

        let mut root_inode: MInode = MInode {
            common: root_cmn, 
            inode: Inode::Directory(root_dir),
            name: "".to_string(),
            children: Vec::new(),
        };

        Scfs::run_dir(reader, endian, &mut root_inode)?;

        Ok(Self {
            endian,
            superblock,
            root_inode,
            enc_param,
            comp_param,
            ucomp_plugin
        })
    }

    fn run_dir<T: Read + Seek>(reader: &mut T, endian: Endian, mino: &mut MInode) -> Result<(), Box<dyn std::error::Error>> {
        let Inode::Directory(dir_ino) = &mino.inode else {
            return Err("not a directory inode".into());
        };
        reader.seek(SeekFrom::Start(dir_ino.offset.into()))?;

        loop {
            //read common inode header
            let common: CommonInode = reader.read_type(endian)?;
            println!("\n[cmn] ({:?}) {:?} ", common.inode_type(), common);

            //read inode data
            let ino_d = read_exact(reader, common.inode_size as usize - 0x10)?;
            let mut ino_r = Cursor::new(ino_d);

            //read name
            let pad_name_size = round_align(common.name_len as u64 +1 , 4);
            let name_bytes = read_exact(reader, pad_name_size as usize)?;
            let name = string_from_bytes(&name_bytes);
            println!("  {name}");

            //parse inode data
            let inode: Inode = match common.inode_type() {
                InodeType::RegularFile => {
                    let i_inode: RegularFileInode = ino_r.read_type(endian)?;
                    println!("[reg] {:?}", i_inode);
                    Inode::RegularFile(i_inode)
                },
                InodeType::Directory => {
                    let i_inode: DirectoryInode = ino_r.read_type(endian)?;
                    println!("[dir] {:?}", i_inode);
                    Inode::Directory(i_inode)
                },
                InodeType::Symlink => {
                    let mut i_inode: SymlinkInode = ino_r.read_type(endian)?;
                    println!("[sym] {:?}", i_inode);

                    //read symlink destination (from reader, after name)
                    let algin= round_align(i_inode.dest_len as u64 , 4)as usize;
                    let sym_dest = string_from_bytes(&read_exact(reader, algin)?[..i_inode.dest_len as usize]);
                    println!(" -> {}" ,sym_dest);
                    i_inode.dest = sym_dest;
  
                    Inode::Symlink(i_inode)
                },
                InodeType::CharDevice => {
                    let i_inode: DeviceInode = ino_r.read_type(endian)?;
                    println!("[chr] {:?}", i_inode);
                    Inode::CharDevice(i_inode)
                },
                InodeType::BlockDevice => {
                    let i_inode: DeviceInode = ino_r.read_type(endian)?;
                    println!("[blk] {:?}", i_inode);
                    Inode::BlockDevice(i_inode)
                },
                InodeType::FIFO => {
                    let i_inode: SpecialInode = ino_r.read_type(endian)?;
                    println!("[fif] {:?}", i_inode);
                    Inode::Fifo(i_inode)
                },
                InodeType::Socket => {
                    let i_inode: SpecialInode = ino_r.read_type(endian)?;
                    println!("[soc] {:?}", i_inode);
                    Inode::Fifo(i_inode)
                },
            };

            let mut nmino = MInode {
                common: common,
                inode: inode, 
                name: name, 
                children: Vec::new(),
            };
            let next_ino_offset = nmino.common.next_ino_offset; //stupid

            //recurse into directory
            if let Inode::Directory(dir) = &nmino.inode { 
                if dir.size != 0 {  //dont run on empty directory
                    Self::run_dir(reader, endian, &mut nmino)?; //<- this will collect children into nmino
                }
            }

            mino.children.push(nmino);

            //go to the next inode
            if next_ino_offset != -1 {   
                reader.seek(SeekFrom::Start(next_ino_offset as u64))?;
            } else { // -1 = end
                break
            }

        };

        Ok(())
    }

    pub fn read_file<T: Read + Seek>(&self, reader: &mut T, mino: &MInode) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
        let Inode::RegularFile(file_ino) = &mino.inode else {
            return Err("not a regularfile inode".into());
        };
        
        let nblk = (file_ino.uncompressed_size as usize).div_ceil(self.superblock.data_blksize());
        reader.seek(SeekFrom::Start(file_ino.data_offset as u64))?;
        let mut blks: Vec<u32> = Vec::new();
        for _i in 0..nblk+1 {
            let blk: u32 = reader.read_type(self.endian)?;
            blks.push(blk);
            //println!("blks[{}]={}", _i, blk);
        }

        let mut out: Vec<u8> = Vec::new();
        for i in 0..nblk {
            let blk_off = blks[i] as u64;
            let blk_size = blks[i+1] as u64 - blk_off;
            //println!("blk [{}], off={}, size={}", i, blk_off, blk_size);

            reader.seek(SeekFrom::Start(blk_off))?;
            let mut blk = read_exact(reader, blk_size as usize)?;

            //if has header ver
            if true {
                let out_size: u32 = Cursor::new(&blk).read_type(self.endian)?;
                //println!("out_size={}", out_size);
                blk = blk[0x10..].to_vec();
                if self.superblock.is_data_encrypted() {
                    //-> Decrypt here <-
                }
                blk.truncate(out_size as usize);
            }

            if self.superblock.is_data_compressed() {
                let blklen = self.superblock.data_blksize()
                    .min(file_ino.uncompressed_size as usize - i * self.superblock.data_blksize());
                let ncblk = blklen.div_ceil(self.superblock.comp_blksize());

                //println!("ncblk={}", ncblk);
                let mut i_rdr = Cursor::new(&blk);
                let mut cblks: Vec<u32> = Vec::new(); 
                for _i in 0..ncblk+1 {
                    let cblk: u32 = i_rdr.read_type(self.endian)?;
                    cblks.push(cblk);
                    //println!("cblks[{}]={}", _i, cblk);
                }

                for ci in 0..ncblk {
                    //println!("cblk [{}], {}..{}", ci, cblks[ci] as usize, cblks[ci + 1] as usize);
                    let data = &blk[cblks[ci] as usize..cblks[ci + 1] as usize];
                    let out_size = self.superblock.comp_blksize().min(blklen - ci* self.superblock.comp_blksize());
                    //println!("out_isze={}", out_size);

                    let decomp = (self.ucomp_plugin.uncompress_data)(&data, out_size, &self.comp_param)?;
                    if decomp.len() != out_size {
                        return Err("decompression output size mismatched".into());
                    }

                    out.extend_from_slice(&decomp);
                }

            } else {
                out.extend_from_slice(&blk);
            }
        }

        Ok(out)
    }

}