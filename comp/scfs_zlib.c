#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <zlib.h>
#include <string.h>

#define PLUGIN_ID	 0x00000001
#define PLUGIN_NAME  "zlib"

static const char COMPPARAM[] = "scfs_compression_zlib\x00\x00";

static void scfs_compress_help(void) {
    puts("scfs_compression_zlib");
}

static int scfs_compress_init(int nopts, char **opts, void **ctx) {
    if (nopts > 0) {
		scfs_compress_help();
		*ctx = NULL;
		return -2;
	}
	
    *ctx = calloc(1, 4);
    return *ctx ? 0 : -3;
}

static void scfs_compress_exit(void *ctx) { 
	free(ctx);
}

static int scfs_compress_get_compparamlen(uint32_t *len, void *ctx) {
    *len = sizeof(COMPPARAM);
    return 0;
}

static int scfs_compress_get_compparam(void *buf, uint32_t *len, int swap, void *ctx) {
    if (*len < sizeof(COMPPARAM)) {
		return -1; /* buffer is smaller than expected */
	}
    memcpy(buf, COMPPARAM, sizeof(COMPPARAM));
    *len = sizeof(COMPPARAM);
    return 0;
}

static int scfs_compress_max_data_len(uint32_t *out_max, uint32_t in_len, void *ctx) {
    *out_max = in_len + (in_len >> 9) + 12;	//match scfs_uncompression_zlib.ko
    return 0;
}

static int scfs_compress_data(void *out, uint32_t *out_len, const void *in, uint32_t in_len, int swap, int file_param, void *ctx) {
    uLongf dl = *out_len;
    if (compress2(out, &dl, in, in_len, 9) != Z_OK) {
		return -1
	}
    *out_len = dl;
    return 0;
}

typedef struct {
    uint32_t id; const char *name;
    int  (*init)(int, char **, void **);
    void (*exit)(void *);
    int  (*get_compparamlen)(uint32_t *, void *);
    int  (*get_compparam)(void *, uint32_t *, int, void *);
    int  (*max_data_len)(uint32_t *, uint32_t, void *);
    int  (*compress_data)(void *, uint32_t *, const void *, uint32_t, int, int, void *);
    void (*help)(void);
} scfs_comp_plugin_t;

static scfs_comp_plugin_t info = {
    PLUGIN_ID,
    PLUGIN_NAME,
    scfs_compress_init,
	scfs_compress_exit,
	scfs_compress_get_compparamlen,
	scfs_compress_get_compparam,
    scfs_compress_max_data_len,
	scfs_compress_data,
	scfs_compress_help
};

const void *scfs_get_comp_plugin_info(void) { return &info; }
