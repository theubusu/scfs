pub const PLUGIN_ID: u32 = 0x40020001;
pub const PLUGIN_NAME: &str = "scfs_uncompression_lzo";

pub const SCFS_PLUGINID_MAJOR_LZO: u32 = 2;
pub const SCFS_PLUGINID_IF_LZO_COMP: u32 = 0;
pub const SCFS_PLUGINID_MINOR_LZO_COMP: u32 = 1;

pub fn scfs_chk_id(id: u32) -> bool {
    if  (id >> 0x1e != 0) || 
        ((id << 2) >> 0x12 != SCFS_PLUGINID_MAJOR_LZO) || 
        ((id & 0xff00) != SCFS_PLUGINID_IF_LZO_COMP) || 
        (SCFS_PLUGINID_MINOR_LZO_COMP < (id & 0xff)) 
    {
        return false
    };
    return true
}

pub fn scfs_chk_compparam(compparam: &[u8]) -> Result<(), Box<dyn std::error::Error>> {
    if compparam.len() != 0 {
        return Err("invalid compparam".into());
    }
    return Ok(())
}

pub fn scfs_set_opt(options: Vec<(String, String)>, _compparam: &[u8]) -> Result<(), Box<dyn std::error::Error>> {
    if options.len() > 0 {
        return Err("invalid argument".into());
    }
    Ok(())
}

pub fn scfs_max_data_len(in_len: usize) -> usize {
    (in_len >> 4) + in_len + 0x43
}

pub fn scfs_uncompress_data(data: &[u8], out_size: usize, _compparam: &[u8]) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let decompressed = lzo::decompress(&data, out_size)?;
    Ok(decompressed)
}