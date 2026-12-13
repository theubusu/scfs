//Decompression plugin
pub struct ScfsUcompPlugin {
    pub id: u32,
    pub name: &'static str,
    pub chk_compparam: fn(&[u8]/*compparam*/) -> Result<(), Box<dyn std::error::Error>>,
    pub uncompress_data: fn(&[u8]/*data*/, usize, /*out size */ &[u8]/*compparam*/) -> Result<Vec<u8>, Box<dyn std::error::Error>>,
    pub chk_id: fn(u32) -> bool,
    pub set_opt: fn(Vec<(String, String)>/*args */, &[u8]/*compparam */) -> Result<(), Box<dyn std::error::Error>>,
    pub max_data_len: fn(usize/*in len*/) -> usize,
}

pub mod ucomp_zlib;
pub mod ucomp_lzo;

pub fn get_ucomp_plugins() -> Vec<ScfsUcompPlugin> {
    return vec![
        ScfsUcompPlugin {
            id: ucomp_zlib::PLUGIN_ID,
            name: ucomp_zlib::PLUGIN_NAME,
            chk_compparam: ucomp_zlib::scfs_chk_compparam,
            uncompress_data: ucomp_zlib::scfs_uncompress_data,
            chk_id: ucomp_zlib::scfs_chk_id,
            set_opt: ucomp_zlib::scfs_set_opt,
            max_data_len: ucomp_zlib::scfs_max_data_len,
        },
        ScfsUcompPlugin {
            id: ucomp_lzo::PLUGIN_ID,
            name: ucomp_lzo::PLUGIN_NAME,
            chk_compparam: ucomp_lzo::scfs_chk_compparam,
            uncompress_data: ucomp_lzo::scfs_uncompress_data,
            chk_id: ucomp_lzo::scfs_chk_id,
            set_opt: ucomp_lzo::scfs_set_opt,
            max_data_len: ucomp_lzo::scfs_max_data_len,
        },
    ]
}

//Decryption plugin
pub struct ScfsDecryptPlugin {
    pub id: u32,
    pub name: &'static str,
    pub chk_encparam: fn(&[u8]/*encparam*/) -> Result<(), Box<dyn std::error::Error>>,
    // ?
    pub chk_id: fn(u32) -> bool,
    // set_opt
    // max_data_len
    // decrypt_data
    // decrypt_metadata
    // decrypt_sg_data
    // decrypt_sg_metadata
    // decrypt_sg_max_num
}