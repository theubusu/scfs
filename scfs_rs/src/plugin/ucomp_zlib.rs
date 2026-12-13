pub const PLUGIN_ID: u32 = 0x40000001;
pub const PLUGIN_NAME: &str = "scfs_uncompression_zlib";

use std::io::Read;
use flate2::read::ZlibDecoder;

pub fn scfs_chk_id(id: u32) -> bool {
    if id == 0 || id == 1 {
        true
    } else {
        false
    }
}

pub fn scfs_chk_compparam(_compparam: &[u8]) -> Result<(), Box<dyn std::error::Error>> {
    return Ok(())
}

pub fn scfs_set_opt(options: Vec<(String, String)>, _compparam: &[u8]) -> Result<(), Box<dyn std::error::Error>> {
    if options.len() > 0 {
        return Err("invalid argument".into());
    }
    Ok(())
}

pub fn scfs_max_data_len(in_len: usize) -> usize {
    in_len + (in_len >> 9) + 12
}

pub fn scfs_uncompress_data(data: &[u8], _out_size: usize, _compparam: &[u8]) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let mut decoder = ZlibDecoder::new(data);
    let mut decompressed = Vec::new();
    decoder.read_to_end(&mut decompressed)?;
    Ok(decompressed)
}