/* ==== Aryan runtime: core ====
 * The runtime is pasted at the top of every compiled program.
 * Everything is `static` so the C compiler can inline and strip what isn't used. */
/* expose the full POSIX + platform APIs (clock_gettime, sigaltstack, ...) */
#define _DEFAULT_SOURCE
#define _DARWIN_C_SOURCE
#include <stdio.h>
#include <stdlib.h>
#include <stdint.h>
#include <stdbool.h>
#include <stdarg.h>
#include <string.h>
#include <math.h>
#include <time.h>
#include <errno.h>
#include <unistd.h>

enum { AR_INT = 0, AR_FLOAT = 1, AR_BOOL = 2, AR_STR = 3 };

typedef struct { const char *ptr; int64_t len; } ar_str;
#define AR_STR(s, n) ((ar_str){(s), (n)})
#define AR_LIT(s) ((ar_str){(s), (int64_t)(sizeof(s) - 1)})

/* a function value: code pointer + captured environment */
typedef struct { void *fn; void *env; } ar_fn;

static int ar_argc;
static char **ar_argv;

static void ar_oom(void) {
    fputs("aryan: out of memory\n", stderr);
    exit(102);
}
static void *ar_xmalloc(size_t n) {
    void *p = malloc(n ? n : 1);
    if (!p) ar_oom();
    return p;
}
/* n * size, refusing to wrap around (a wrapped size would allocate too little) */
static size_t ar_size(size_t n, size_t size, size_t extra) {
    if (size && n > (SIZE_MAX - extra) / size) {
        fputs("aryan: that's too big to fit in memory\n", stderr);
        exit(102);
    }
    return n * size + extra;
}
static void *ar_xrealloc(void *p, size_t n) {
    p = realloc(p, n ? n : 1);
    if (!p) ar_oom();
    return p;
}

/* bump allocator for small immutable things (strings, closure envs) */
static char *ar_arena_ptr = NULL;
static size_t ar_arena_left = 0;
static void *ar_alloc(size_t n) {
    n = (n + 15) & ~(size_t)15;
    if (n > ar_arena_left) {
        if (n > (1u << 16)) return ar_xmalloc(n); /* big things get their own block */
        ar_arena_ptr = ar_xmalloc(1u << 20);
        ar_arena_left = 1u << 20;
    }
    void *p = ar_arena_ptr;
    ar_arena_ptr += n;
    ar_arena_left -= n;
    return p;
}

#if defined(__GNUC__)
#define AR_NORETURN __attribute__((noreturn))
#define AR_UNLIKELY(x) __builtin_expect(!!(x), 0)
#else
#define AR_NORETURN
#define AR_UNLIKELY(x) (x)
#endif

static AR_NORETURN void ar_die(int code, int line, const char *prefix, const char *fmt, ...) {
    fflush(stdout);
    fprintf(stderr, "\n%s", prefix);
    if (line > 0) fprintf(stderr, " (line %d)", line);
    fputs(": ", stderr);
    va_list ap;
    va_start(ap, fmt);
    vfprintf(stderr, fmt, ap);
    va_end(ap);
    fputc('\n', stderr);
    exit(code);
}
#define ar_panic(line, ...) ar_die(101, line, "\xf0\x9f\x92\xa5 aryan panic", __VA_ARGS__)

static ar_str ar_copy_buf(const char *buf, int64_t n) {
    char *p = ar_alloc((size_t)n + 1);
    if (n > 0) memcpy(p, buf, (size_t)n);
    p[n] = 0;
    return AR_STR(p, n);
}

static const char *ar_cstr(ar_str s) { return ar_copy_buf(s.ptr, s.len).ptr; }

static ar_str ar_concat(ar_str a, ar_str b) {
    if (a.len == 0) return b;
    if (b.len == 0) return a;
    char *p = ar_alloc((size_t)(a.len + b.len));
    memcpy(p, a.ptr, (size_t)a.len);
    memcpy(p + a.len, b.ptr, (size_t)b.len);
    return AR_STR(p, a.len + b.len);
}

static int ar_fmt_float(char *buf, size_t cap, double v) {
    int n = 0;
    for (int prec = 15; prec <= 17; prec++) { /* shortest text that round-trips */
        n = snprintf(buf, cap, "%.*g", prec, v);
        if (strtod(buf, NULL) == v) break;
    }
    if (!strpbrk(buf, ".eni")) { buf[n++] = '.'; buf[n++] = '0'; buf[n] = 0; } /* 3 -> 3.0 */
    return n;
}

static ar_str ar_str_int(int64_t v) {
    char buf[32];
    int n = snprintf(buf, sizeof buf, "%lld", (long long)v);
    return ar_copy_buf(buf, n);
}
static ar_str ar_str_float(double v) {
    char buf[64];
    return ar_copy_buf(buf, ar_fmt_float(buf, sizeof buf, v));
}
static ar_str ar_str_bool(bool b) { return b ? AR_LIT("yep") : AR_LIT("nope"); }

static bool ar_str_eq(ar_str a, ar_str b) {
    return a.len == b.len && (a.len == 0 || memcmp(a.ptr, b.ptr, (size_t)a.len) == 0);
}
static int ar_str_cmp(ar_str a, ar_str b) {
    int64_t n = a.len < b.len ? a.len : b.len;
    int c = n ? memcmp(a.ptr, b.ptr, (size_t)n) : 0;
    if (c) return c;
    return (a.len > b.len) - (a.len < b.len);
}

static void ar_print(ar_str s, bool newline) {
    if (s.len > 0) fwrite(s.ptr, 1, (size_t)s.len, stdout);
    if (newline) fputc('\n', stdout);
}
static void ar_eprint(ar_str s) {
    fflush(stdout);
    if (s.len > 0) fwrite(s.ptr, 1, (size_t)s.len, stderr);
    fputc('\n', stderr);
}

/* ---- integer math that never hits undefined behaviour ---- */
static inline int64_t ar_div(int64_t a, int64_t b, int line) {
    if (AR_UNLIKELY(b == 0)) ar_panic(line, "divided by zero (the void stares back)");
    if (b == -1) return (int64_t)(0 - (uint64_t)a);
    return a / b;
}
static inline int64_t ar_mod(int64_t a, int64_t b, int line) {
    if (AR_UNLIKELY(b == 0)) ar_panic(line, "modulo by zero (the void stares back)");
    if (b == -1) return 0;
    return a % b;
}
static int64_t ar_ipow(int64_t b, int64_t e, int line) {
    if (e < 0) ar_panic(line, "int ^ negative power - use floats: to_float(x) ^ %lld", (long long)e);
    uint64_t r = 1, x = (uint64_t)b;
    while (e) { if (e & 1) r *= x; x *= x; e >>= 1; }
    return (int64_t)r;
}
static int64_t ar_gcd(int64_t a, int64_t b) {
    if (a < 0) a = -a;
    if (b < 0) b = -b;
    while (b) { int64_t t = a % b; a = b; b = t; }
    return a;
}

/* ---- builtin optional / result shapes ---- */
typedef struct { bool has; int64_t val; } opt_int;
typedef struct { bool has; double val; } opt_float;
typedef struct { bool has; ar_str val; } opt_str;
typedef struct { bool ok; int64_t val; ar_str err; } res_int;
typedef struct { bool ok; double val; ar_str err; } res_float;
typedef struct { bool ok; ar_str val; ar_str err; } res_str;
typedef struct { bool ok; ar_str err; } res_void;

/* ---- string builder ---- */
typedef struct { char *p; int64_t len, cap; } ar_sb;
static void ar_sb_grow(ar_sb *b, int64_t need) {
    if (b->len + need <= b->cap) return;
    int64_t nc = b->cap ? b->cap * 2 : 64;
    while (nc < b->len + need) nc *= 2;
    b->p = ar_xrealloc(b->p, (size_t)nc);
    b->cap = nc;
}
static void ar_sb_add(ar_sb *b, ar_str s) {
    if (!s.len) return;
    ar_sb_grow(b, s.len);
    memcpy(b->p + b->len, s.ptr, (size_t)s.len);
    b->len += s.len;
}
static void ar_sb_addc(ar_sb *b, const char *s) { ar_sb_add(b, AR_STR(s, (int64_t)strlen(s))); }
static void ar_sb_byte(ar_sb *b, char c) { ar_sb_grow(b, 1); b->p[b->len++] = c; }
static void ar_sb_int(ar_sb *b, int64_t v) {
    char buf[32];
    int n = snprintf(buf, sizeof buf, "%lld", (long long)v);
    ar_sb_add(b, AR_STR(buf, n));
}
static void ar_sb_float(ar_sb *b, double v) {
    char buf[64];
    ar_sb_add(b, AR_STR(buf, ar_fmt_float(buf, sizeof buf, v)));
}
static void ar_sb_json_float(ar_sb *b, double v) {
    if (!isfinite(v)) ar_sb_addc(b, "null");
    else ar_sb_float(b, v);
}
static void ar_sb_quote(ar_sb *b, ar_str s) { /* JSON-style escaping */
    ar_sb_byte(b, '"');
    for (int64_t i = 0; i < s.len; i++) {
        unsigned char c = (unsigned char)s.ptr[i];
        switch (c) {
            case '"': ar_sb_addc(b, "\\\""); break;
            case '\\': ar_sb_addc(b, "\\\\"); break;
            case '\n': ar_sb_addc(b, "\\n"); break;
            case '\t': ar_sb_addc(b, "\\t"); break;
            case '\r': ar_sb_addc(b, "\\r"); break;
            default:
                if (c < 0x20) {
                    char buf[8];
                    snprintf(buf, sizeof buf, "\\u%04x", c);
                    ar_sb_addc(b, buf);
                } else ar_sb_byte(b, (char)c);
        }
    }
    ar_sb_byte(b, '"');
}
static ar_str ar_sb_done(ar_sb *b) { return AR_STR(b->p ? b->p : "", b->len); }

/* ---- randomness (splitmix64) ---- */
static uint64_t ar_rng = 0;
static bool ar_rng_seeded = false;
static uint64_t ar_rand_u64(void) {
    if (!ar_rng_seeded) {
        struct timespec ts;
        clock_gettime(CLOCK_REALTIME, &ts);
        ar_rng = (uint64_t)ts.tv_nsec ^ ((uint64_t)ts.tv_sec << 32) ^ (uint64_t)(uintptr_t)&ts;
        ar_rng_seeded = true;
    }
    uint64_t z = (ar_rng += 0x9e3779b97f4a7c15ULL);
    z = (z ^ (z >> 30)) * 0xbf58476d1ce4e5b9ULL;
    z = (z ^ (z >> 27)) * 0x94d049bb133111ebULL;
    return z ^ (z >> 31);
}
static void ar_seed(int64_t s) { ar_rng = (uint64_t)s; ar_rng_seeded = true; }
static double ar_random(void) { return (double)(ar_rand_u64() >> 11) * 0x1.0p-53; }
static int64_t ar_random_int(int64_t lo, int64_t hi, int line) {
    if (hi < lo) ar_panic(line, "random_int(%lld, %lld): the range is backwards", (long long)lo, (long long)hi);
    uint64_t span = (uint64_t)hi - (uint64_t)lo + 1;
    if (span == 0) return (int64_t)ar_rand_u64();
    return (int64_t)((uint64_t)lo + ar_rand_u64() % span);
}

/* ---- time ---- */
/* float -> int without C undefined behaviour: nan and out-of-range values panic */
static int64_t ar_f2i(double x, int line) {
    if (!(x >= -9223372036854775808.0 && x < 9223372036854775808.0))
        ar_panic(line, "can't turn %g into an int (it doesn't fit in 64 bits)", x);
    return (int64_t)x;
}

/* deep recursion overflows the stack; say so instead of a bare segfault */
#include <signal.h>
#if defined(__has_feature)
#if __has_feature(address_sanitizer)
#define AR_HAS_ASAN 1
#endif
#endif
#if defined(__SANITIZE_ADDRESS__)
#define AR_HAS_ASAN 1
#endif
static void ar_on_crash(int sig) {
    (void)sig;
    static const char msg[] = "\n\xf0\x9f\x92\xa5 aryan panic: the program crashed (stack overflow - most likely a spell that calls itself forever)\n";
    fflush(stdout);
    if (write(2, msg, sizeof msg - 1) < 0) {}
    _exit(101);
}
static void ar_install_crash_handler(void) {
#ifndef AR_HAS_ASAN
    static char altstack[1 << 16];
    stack_t ss = {0};
    ss.ss_sp = altstack;
    ss.ss_size = sizeof altstack;
    if (sigaltstack(&ss, NULL) != 0) return;
    struct sigaction sa;
    memset(&sa, 0, sizeof sa);
    sa.sa_handler = ar_on_crash;
    sa.sa_flags = SA_ONSTACK;
    sigaction(SIGSEGV, &sa, NULL);
    sigaction(SIGBUS, &sa, NULL);
#endif
}

static double ar_clock(void) {
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return (double)ts.tv_sec + (double)ts.tv_nsec * 1e-9;
}
static double ar_now(void) {
    struct timespec ts;
    clock_gettime(CLOCK_REALTIME, &ts);
    return (double)ts.tv_sec + (double)ts.tv_nsec * 1e-9;
}
static void ar_sleep_ms(int64_t ms) {
    if (ms <= 0) return;
    struct timespec ts = {(time_t)(ms / 1000), (long)(ms % 1000) * 1000000L};
    nanosleep(&ts, NULL);
}

/* ---- UTF-8 ---- */
static inline int ar_u8len(unsigned char c) {
    if (c < 0x80) return 1;
    if ((c >> 5) == 6) return 2;
    if ((c >> 4) == 14) return 3;
    if ((c >> 3) == 30) return 4;
    return 1;
}
static int64_t ar_str_len(ar_str s) { /* length in characters */
    int64_t n = 0;
    for (int64_t i = 0; i < s.len; i++) n += ((unsigned char)s.ptr[i] & 0xC0) != 0x80;
    return n;
}
static int64_t ar_char_off(ar_str s, int64_t ci) { /* byte offset of character index ci */
    int64_t i = 0;
    while (ci > 0 && i < s.len) { i += ar_u8len((unsigned char)s.ptr[i]); ci--; }
    return i > s.len ? s.len : i;
}
static void ar_u8put(ar_sb *b, uint32_t cp) {
    if (cp < 0x80) ar_sb_byte(b, (char)cp);
    else if (cp < 0x800) { ar_sb_byte(b, (char)(0xC0 | (cp >> 6))); ar_sb_byte(b, (char)(0x80 | (cp & 0x3F))); }
    else if (cp < 0x10000) {
        ar_sb_byte(b, (char)(0xE0 | (cp >> 12)));
        ar_sb_byte(b, (char)(0x80 | ((cp >> 6) & 0x3F)));
        ar_sb_byte(b, (char)(0x80 | (cp & 0x3F)));
    } else {
        ar_sb_byte(b, (char)(0xF0 | (cp >> 18)));
        ar_sb_byte(b, (char)(0x80 | ((cp >> 12) & 0x3F)));
        ar_sb_byte(b, (char)(0x80 | ((cp >> 6) & 0x3F)));
        ar_sb_byte(b, (char)(0x80 | (cp & 0x3F)));
    }
}
static uint32_t ar_u8get(ar_str s, int64_t i) {
    unsigned char c = (unsigned char)s.ptr[i];
    int n = ar_u8len(c);
    if (n == 1 || i + n > s.len) return c;
    uint32_t cp = c & (0xFF >> (n + 1));
    for (int k = 1; k < n; k++) cp = (cp << 6) | ((unsigned char)s.ptr[i + k] & 0x3F);
    return cp;
}
