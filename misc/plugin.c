typedef struct scfs_comp_plugin {
    uint32_t    id;
    const char *name;
    int  (*init)(int nopts, char **opts, void **ctx);
    void (*exit)(void *ctx);
    int  (*get_compparamlen)(uint32_t *len, void *ctx);
    int  (*get_compparam)(void *buf, uint32_t *len, int swap, void *ctx);
    int  (*max_data_len)(uint32_t *out_max, uint32_t in_len, void *ctx);
    int  (*compress_data)(void *out, uint32_t *out_len, const void *in, uint32_t in_len, int swap, int file_param, void *ctx);
    void (*help)(void);
} scfs_comp_plugin_t;