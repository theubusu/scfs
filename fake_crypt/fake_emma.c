/*
 * fake_emma.c - LD_PRELOAD shim standing in for /dev/emma_crypt0
 *
 * Intercepts open()/open64()/close()/ioctl() so that mkscfs' emma plugin
 * never touches the real device. When the plugin opens "/dev/emma_crypt0"
 * we hand back an fd for /dev/null and remember it. An ioctl 0xc0146301 on
 * that fd is handled in-process by transform() below.
 *
 * This version deliberately avoids dlsym() and the scanf family: a modern
 * cross toolchain turns those into GLIBC_2.34 / GLIBC_2.38 imports, which an
 * older target libc does not have. Everything that is not the emma device is
 * forwarded with raw syscalls instead.
 *
 * Build (big-endian MIPS o32). No -ldl needed:
 *   mips-linux-gnu-gcc -EB -mabi=32 -march=mips2 -mhard-float -fPIC -shared -O2 \
 *       -fno-stack-protector -U_FORTIFY_SOURCE -o fake_emma.so fake_emma.c
 *
 * Check which glibc versions it needs (all should be old):
 *   mips-linux-gnu-objdump -T fake_emma.so | grep -o 'GLIBC_[0-9.]*' | sort -uV
 *
 * Run (use -E so the variables reach the guest, not the host qemu):
 *   qemu-mips -E LD_LIBRARY_PATH=. -E LD_PRELOAD=./fake_emma.so \
 *       -E EMMA_SHIM_LOG=1 ./mkscfs --enc=emma3r --comp=zlib -v /tmp/demo out.scfs
 *
 * Do NOT pass --nodenc / --nomenc, otherwise the device path is skipped.
 *
 * Env vars:
 *   EMMA_SHIM_LOG=1      log every call to stderr
 *   EMMA_SHIM_MODE=xor   use the XOR demo transform (default: plain copy)
 *   EMMA_SHIM_KEY=hex    key bytes for the XOR demo, e.g. 00112233445566778899aabbccddeeff
 */
#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <stdarg.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/syscall.h>
#include <sys/types.h>
#include <unistd.h>

#define EMMA_DEV   "/dev/emma_crypt0"
#define EMMA_IOCTL 0xc0146301UL
#define MAX_FDS    256

/* 5 x u32 on the 32-bit MIPS target */
struct emma_crypt_req {
    uint32_t op;      /* always 1 in the calls seen */
    uint32_t sel;     /* always 0xd0 in the calls seen */
    void    *src;
    void    *dst;
    uint32_t len;     /* multiple of 16 */
};

_Static_assert(sizeof(void *) != 4 || sizeof(struct emma_crypt_req) == 20,
               "request struct must be 20 bytes on the 32-bit target");

static unsigned char tracked[MAX_FDS];

/* ------------------------------------------------------------------ */
/* raw syscall forwarding (no dlsym)                                  */
/* ------------------------------------------------------------------ */

static int raw_open(const char *path, int flags, mode_t mode)
{
#ifdef SYS_open
    return (int)syscall(SYS_open, path, flags, mode);
#else
    return (int)syscall(SYS_openat, AT_FDCWD, path, flags, mode);
#endif
}

static int raw_close(int fd)
{
    return (int)syscall(SYS_close, fd);
}

static int raw_ioctl(int fd, unsigned long req, void *arg)
{
    return (int)syscall(SYS_ioctl, fd, req, arg);
}

/* ------------------------------------------------------------------ */
/* EDIT HERE: the transformation applied to every block               */
/* ------------------------------------------------------------------ */

static uint8_t xor_key[64];
static size_t  xor_keylen;
static int     xor_key_loaded;

static int hexval(int c)
{
    if (c >= '0' && c <= '9') return c - '0';
    if (c >= 'a' && c <= 'f') return c - 'a' + 10;
    if (c >= 'A' && c <= 'F') return c - 'A' + 10;
    return -1;
}

static void load_xor_key(void)
{
    const char *h = getenv("EMMA_SHIM_KEY");
    size_t i, n;

    xor_key_loaded = 1;
    xor_keylen = 0;
    if (!h)
        return;
    n = strlen(h);
    for (i = 0; i + 1 < n && xor_keylen < sizeof xor_key; i += 2) {
        int hi = hexval(h[i]), lo = hexval(h[i + 1]);
        if (hi < 0 || lo < 0)
            break;
        xor_key[xor_keylen++] = (uint8_t)((hi << 4) | lo);
    }
}

/*
 * in      : copy of the plaintext (already padded to a multiple of 16)
 * out     : buffer to fill with the "ciphertext", same length
 * is_meta : 1 for metadata calls (src == dst in mkscfs), 0 for data blocks
 * call_no : 0,1,2,... counter over all calls
 *
 * Return 0 on success, nonzero to make the ioctl fail.
 *
 * For data blocks `out` is the area after mkscfs' 16-byte block header, so
 * the header (original length) is not visible here.
 */
static int transform(const uint8_t *in, uint8_t *out, uint32_t len,
                     int is_meta, unsigned call_no,
                     const struct emma_crypt_req *r)
{
    const char *mode = getenv("EMMA_SHIM_MODE");
    uint32_t i;

    (void)is_meta; (void)call_no; (void)r;

    if (mode && strcmp(mode, "xor") == 0) {
        if (!xor_key_loaded)
            load_xor_key();
        if (xor_keylen == 0) {
            fprintf(stderr, "fake_emma: EMMA_SHIM_MODE=xor needs EMMA_SHIM_KEY\n");
            return 1;
        }
        for (i = 0; i < len; i++)
            out[i] = in[i] ^ xor_key[i % xor_keylen];
        return 0;
    }

    /* default: identity */
    memcpy(out, in, len);
    return 0;
}

/* ------------------------------------------------------------------ */
/* ioctl handling                                                     */
/* ------------------------------------------------------------------ */

static int emma_crypt(struct emma_crypt_req *r)
{
    static unsigned call_no;
    uint8_t *tmp;
    int is_meta, rc;
    unsigned n = call_no++;

    if (!r || !r->src || !r->dst) {
        errno = EFAULT;
        return -1;
    }
    if (r->len == 0 || (r->len & 15)) {
        errno = EINVAL;
        return -1;
    }

    is_meta = (r->src == r->dst);

    if (getenv("EMMA_SHIM_LOG")) {
        const uint8_t *p = r->src;
        unsigned i, k = r->len < 16 ? r->len : 16;
        fprintf(stderr, "fake_emma: #%u %s op=%u sel=0x%x len=%u in[0..]=",
                n, is_meta ? "meta" : "data",
                (unsigned)r->op, (unsigned)r->sel, (unsigned)r->len);
        for (i = 0; i < k; i++)
            fprintf(stderr, "%02x", p[i]);
        fputc('\n', stderr);
    }

    /* work from a copy so transform() never sees src/dst overlap */
    tmp = malloc(r->len);
    if (!tmp) {
        errno = ENOMEM;
        return -1;
    }
    memcpy(tmp, r->src, r->len);
    rc = transform(tmp, r->dst, r->len, is_meta, n, r);
    free(tmp);

    if (rc) {
        errno = EIO;
        return -1;
    }
    return 0;
}

/* ------------------------------------------------------------------ */
/* libc interposition                                                 */
/* ------------------------------------------------------------------ */

static int do_open(const char *path, int flags, mode_t mode, int lfs)
{
    int fd;

    if (path && strcmp(path, EMMA_DEV) == 0) {
        fd = raw_open("/dev/null", O_RDWR, 0);
        if (fd >= MAX_FDS) {
            raw_close(fd);
            errno = EMFILE;
            return -1;
        }
        if (fd >= 0)
            tracked[fd] = 1;
        return fd;
    }

#ifdef O_LARGEFILE
    if (lfs)
        flags |= O_LARGEFILE;
#else
    (void)lfs;
#endif
    return raw_open(path, flags, mode);
}

/* The asm labels pin the exported symbol names. A plain `int open(...)` gets
 * redirected to open64 by the libc headers when _FILE_OFFSET_BITS=64 (some
 * MIPS toolchains default to it) and then collides with the open64 below. */
int shim_open(const char *path, int flags, ...) __asm__("open");
int shim_open64(const char *path, int flags, ...) __asm__("open64");

int shim_open(const char *path, int flags, ...)
{
    mode_t mode = 0;
    if (flags & O_CREAT) {
        va_list ap;
        va_start(ap, flags);
        mode = va_arg(ap, int);
        va_end(ap);
    }
    return do_open(path, flags, mode, 0);
}

int shim_open64(const char *path, int flags, ...)
{
    mode_t mode = 0;
    if (flags & O_CREAT) {
        va_list ap;
        va_start(ap, flags);
        mode = va_arg(ap, int);
        va_end(ap);
    }
    return do_open(path, flags, mode, 1);
}

int close(int fd)
{
    if (fd >= 0 && fd < MAX_FDS)
        tracked[fd] = 0;
    return raw_close(fd);
}

int ioctl(int fd, unsigned long req, ...)
{
    va_list ap;
    void *arg;

    va_start(ap, req);
    arg = va_arg(ap, void *);
    va_end(ap);

    if (fd >= 0 && fd < MAX_FDS && tracked[fd]) {
        if (req != EMMA_IOCTL) {
            errno = ENOTTY;
            return -1;
        }
        return emma_crypt(arg);
    }

    return raw_ioctl(fd, req, arg);
}