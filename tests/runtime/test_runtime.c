/* Unit tests for the Aryan C runtime. The runtime files are included in the
 * same order the compiler pastes them. Build/run with ./run.sh */
#include "../../src/runtime/core.c"
#include "../../src/runtime/list.c"
#include "../../src/runtime/map.c"
#include "../../src/runtime/text.c"
#include "../../src/runtime/data.c"
#include "../../src/runtime/io.c"
#include "../../src/runtime/jokes.c"

#include <unistd.h>

static int t_pass = 0, t_fail = 0;
static FILE *t_out; /* a private copy of stderr: tests redirect stdout/stderr to /dev/null */
#define CHECK(c) do { if (c) t_pass++; else { t_fail++; fprintf(t_out, "FAIL %s:%d: %s\n", __FILE__, __LINE__, #c); } } while (0)
#define S(x) AR_LIT(x)
#define CHECK_STR(got, lit) do { ar_str g_ = (got); \
    if (ar_str_eq(g_, S(lit))) t_pass++; \
    else { t_fail++; fprintf(t_out, "FAIL %s:%d: got \"%.*s\" want \"%s\"\n", __FILE__, __LINE__, (int)g_.len, g_.ptr, lit); } } while (0)
#define CHECK_NEAR(a, b) CHECK(fabs((double)(a) - (double)(b)) < 1e-9)

/* ---- helpers ---- */
static ar_list mk_i(int64_t n, const int64_t *v) {
    ar_list l = ar_list_alloc(n, 8);
    for (int64_t i = 0; i < n; i++) { ar_list_push(&l, &v[i], 8, NULL); }
    return l;
}
#define LI(...) mk_i((int64_t)(sizeof((int64_t[]){__VA_ARGS__}) / 8), (int64_t[]){__VA_ARGS__})
static ar_list mk_f(int64_t n, const double *v) {
    ar_list l = {0};
    for (int64_t i = 0; i < n; i++) ar_list_push(&l, &v[i], 8, NULL);
    return l;
}
#define LF(...) mk_f((int64_t)(sizeof((double[]){__VA_ARGS__}) / 8), (double[]){__VA_ARGS__})
static ar_list mk_s(int64_t n, const char *const *v) {
    ar_list l = {0};
    for (int64_t i = 0; i < n; i++) ar_push_str(&l, AR_STR(v[i], (int64_t)strlen(v[i])));
    return l;
}
#define LS(...) mk_s((int64_t)(sizeof((const char *[]){__VA_ARGS__}) / sizeof(char *)), (const char *[]){__VA_ARGS__})
static bool li_eq(ar_list l, int64_t n, const int64_t *v) {
    if (l.len != n) return false;
    for (int64_t i = 0; i < n; i++) if (AR_LDATA(l, int64_t)[i] != v[i]) return false;
    return true;
}
#define CHECK_LI(l, ...) CHECK(li_eq((l), (int64_t)(sizeof((int64_t[]){__VA_ARGS__}) / 8), (int64_t[]){__VA_ARGS__}))
#define CHECK_EMPTY_LI(l) CHECK((l).len == 0)
static bool ls_eq(ar_list l, int64_t n, const char *const *v) {
    if (l.len != n) return false;
    for (int64_t i = 0; i < n; i++)
        if (!ar_str_eq(AR_LDATA(l, ar_str)[i], AR_STR(v[i], (int64_t)strlen(v[i])))) return false;
    return true;
}
#define CHECK_LS(l, ...) CHECK(ls_eq((l), (int64_t)(sizeof((const char *[]){__VA_ARGS__}) / sizeof(char *)), (const char *[]){__VA_ARGS__}))
static ar_str ST(const char *s) { return AR_STR(s, (int64_t)strlen(s)); }
static int64_t li_at(ar_list l, int64_t i) { return AR_LDATA(l, int64_t)[i]; }
static void li_push(ar_list *l, int64_t v) { ar_list_push(l, &v, 8, NULL); }

/* ---- core ---- */
static void test_core(void) {
    CHECK_STR(ar_str_float(3.0), "3.0");
    CHECK_STR(ar_str_float(0.1), "0.1");
    CHECK_STR(ar_str_float(2.5), "2.5");
    CHECK_STR(ar_str_float(-2.5), "-2.5");
    CHECK_STR(ar_str_float(0.0), "0.0");
    CHECK_STR(ar_str_float(-0.0), "-0.0");
    CHECK_STR(ar_str_float(1e100), "1e+100");
    CHECK_STR(ar_str_float(1.5e-7), "1.5e-07");
    CHECK_STR(ar_str_float(1.0 / 3.0), "0.3333333333333333");
    CHECK_STR(ar_str_float(0.1 + 0.2), "0.30000000000000004");
    CHECK_STR(ar_str_float(100000.0), "100000.0");
    CHECK_STR(ar_str_float(123456789.0), "123456789.0");
    CHECK_STR(ar_str_float(INFINITY), "inf");
    CHECK_STR(ar_str_float(-INFINITY), "-inf");
    CHECK(strstr(ar_cstr(ar_str_float(NAN)), "nan") != NULL);
    CHECK_STR(ar_str_float(5e-324), "4.94065645841247e-324");
    { ar_str s = ar_str_float(1.7976931348623157e308); CHECK(strtod(ar_cstr(s), NULL) == 1.7976931348623157e308); }
    /* every formatted float must round-trip */
    double vals[] = {0.1, 0.7, 1.1, 2.675, 1e21, 1e-5, 123.456, 9007199254740993.0, 3.141592653589793, 1e15, 1e16};
    for (size_t i = 0; i < sizeof vals / sizeof *vals; i++)
        CHECK(strtod(ar_cstr(ar_str_float(vals[i])), NULL) == vals[i]);
    CHECK_STR(ar_str_int(0), "0");
    CHECK_STR(ar_str_int(-42), "-42");
    CHECK_STR(ar_str_int(INT64_MIN), "-9223372036854775808");
    CHECK_STR(ar_str_bool(true), "yep");
    CHECK_STR(ar_str_bool(false), "nope");

    CHECK_STR(ar_concat(S("ab"), S("cd")), "abcd");
    CHECK_STR(ar_concat(S(""), S("cd")), "cd");
    CHECK_STR(ar_concat(S("ab"), S("")), "ab");
    CHECK(ar_str_eq(S("a"), S("a")) && !ar_str_eq(S("a"), S("b")) && !ar_str_eq(S("a"), S("ab")));
    CHECK(ar_str_eq((ar_str){0}, S("")));
    CHECK(ar_str_cmp(S("a"), S("b")) < 0 && ar_str_cmp(S("b"), S("a")) > 0 && ar_str_cmp(S("a"), S("a")) == 0);
    CHECK(ar_str_cmp(S("a"), S("ab")) < 0 && ar_str_cmp(S("ab"), S("a")) > 0 && ar_str_cmp(S(""), S("")) == 0);
    CHECK(ar_str_cmp((ar_str){0}, S("x")) < 0);
    { const char *c = ar_cstr((ar_str){0}); CHECK(c[0] == 0); }
    { const char *c = ar_cstr(S("hi")); CHECK(strcmp(c, "hi") == 0); }

    /* integer math */
    CHECK(ar_div(7, 2, 0) == 3);
    CHECK(ar_div(-7, 2, 0) == -3);
    CHECK(ar_div(7, -2, 0) == -3);
    CHECK(ar_div(-7, -2, 0) == 3);
    CHECK(ar_div(0, 5, 0) == 0);
    CHECK(ar_div(INT64_MIN, -1, 0) == INT64_MIN);
    CHECK(ar_div(INT64_MAX, -1, 0) == -INT64_MAX);
    CHECK(ar_div(INT64_MIN, 1, 0) == INT64_MIN);
    CHECK(ar_div(5, -1, 0) == -5);
    CHECK(ar_mod(7, 3, 0) == 1);
    CHECK(ar_mod(-7, 3, 0) == -1);
    CHECK(ar_mod(7, -3, 0) == 1);
    CHECK(ar_mod(INT64_MIN, -1, 0) == 0);
    CHECK(ar_mod(5, -1, 0) == 0);
    CHECK(ar_ipow(2, 10, 0) == 1024);
    CHECK(ar_ipow(-2, 3, 0) == -8);
    CHECK(ar_ipow(7, 0, 0) == 1);
    CHECK(ar_ipow(0, 0, 0) == 1);
    CHECK(ar_ipow(0, 5, 0) == 0);
    CHECK(ar_ipow(1, 1000000, 0) == 1);
    CHECK(ar_ipow(-1, 1000001, 0) == -1);
    CHECK(ar_ipow(2, 62, 0) == (int64_t)1 << 62);
    CHECK(ar_ipow(2, 63, 0) == INT64_MIN);
    CHECK(ar_ipow(2, 64, 0) == 0);
    CHECK(ar_ipow(10, 18, 0) == 1000000000000000000LL);
    CHECK(ar_gcd(12, 18) == 6 && ar_gcd(-12, 18) == 6 && ar_gcd(0, 5) == 5 && ar_gcd(0, 0) == 0);

    /* string builder */
    ar_sb b = {0};
    ar_sb_addc(&b, "x=");
    ar_sb_int(&b, -5);
    ar_sb_byte(&b, ' ');
    ar_sb_float(&b, 1.5);
    CHECK_STR(ar_sb_done(&b), "x=-5 1.5");
    ar_sb big = {0};
    for (int i = 0; i < 100000; i++) ar_sb_byte(&big, 'a' + i % 26);
    CHECK(big.len == 100000 && big.p[99999] == 'a' + 99999 % 26);
    ar_sb q = {0};
    ar_sb_quote(&q, ST("a\"b\\c\nd\te\r\x01"));
    CHECK_STR(ar_sb_done(&q), "\"a\\\"b\\\\c\\nd\\te\\r\\u0001\"");
    CHECK_STR(ar_str_quote(S("hi")), "\"hi\"");
    ar_sb jf = {0};
    ar_sb_json_float(&jf, NAN);
    ar_sb_json_float(&jf, 2.0);
    CHECK_STR(ar_sb_done(&jf), "null2.0");
    CHECK_STR(ar_sb_done(&(ar_sb){0}), "");

    /* arena */
    for (int i = 0; i < 5000; i++) {
        char *p = ar_alloc(1000);
        memset(p, i, 1000);
    }
    char *bigblk = ar_alloc(200000);
    memset(bigblk, 1, 200000);
    CHECK(bigblk[199999] == 1);

    /* utf-8 */
    CHECK(ar_u8len('a') == 1 && ar_u8len(0xC3) == 2 && ar_u8len(0xE2) == 3 && ar_u8len(0xF0) == 4 && ar_u8len(0x80) == 1);
    ar_sb u = {0};
    uint32_t cps[] = {0x41, 0xE9, 0x20AC, 0x1D504, 0x10FFFF};
    for (int i = 0; i < 5; i++) ar_u8put(&u, cps[i]);
    ar_str us = ar_sb_done(&u);
    CHECK(us.len == 1 + 2 + 3 + 4 + 4);
    int64_t off = 0;
    for (int i = 0; i < 5; i++) { CHECK(ar_u8get(us, off) == cps[i]); off += ar_u8len((unsigned char)us.ptr[off]); }
    CHECK(ar_str_len(us) == 5);
    CHECK(ar_u8get(AR_STR("\xE2\x82", 2), 0) == 0xE2); /* truncated sequence falls back to the raw byte */

    /* rng */
    ar_seed(42);
    uint64_t r1 = ar_rand_u64(), r2 = ar_rand_u64();
    ar_seed(42);
    CHECK(ar_rand_u64() == r1 && ar_rand_u64() == r2 && r1 != r2);
    int ok = 1;
    for (int i = 0; i < 10000; i++) {
        double d = ar_random();
        int64_t v = ar_random_int(-3, 3, 0);
        if (d < 0 || d >= 1 || v < -3 || v > 3) ok = 0;
    }
    CHECK(ok);
    CHECK(ar_random_int(5, 5, 0) == 5);
    (void)ar_random_int(INT64_MIN, INT64_MAX, 0);
    CHECK(ar_random_int(INT64_MAX - 1, INT64_MAX, 0) >= INT64_MAX - 1);
    int seen[4] = {0};
    for (int i = 0; i < 1000; i++) seen[ar_random_int(0, 3, 0)]++;
    CHECK(seen[0] && seen[1] && seen[2] && seen[3]);

    CHECK(ar_clock() >= 0 && ar_now() > 1e9);
    ar_sleep_ms(1);
    ar_sleep_ms(-5);
}

/* ---- lists ---- */
static void test_lists(void) {
    ar_list l = {0};
    CHECK(l.len == 0);
    for (int64_t i = 0; i < 1000; i++) li_push(&l, i * 2);
    CHECK(l.len == 1000 && l.b->rc == 1 && l.b->cap >= 1000);
    int good = 1;
    for (int64_t i = 0; i < 1000; i++) if (li_at(l, i) != i * 2) good = 0;
    CHECK(good);
    CHECK(*(int64_t *)ar_list_at(l, -1, 8, 0) == 1998);
    CHECK(*(int64_t *)ar_list_at(l, 0, 8, 0) == 0);
    CHECK(ar_idx(-1, 5, 0) == 4 && ar_idx(0, 5, 0) == 0 && ar_idx(-5, 5, 0) == 0);

    /* copy-on-write */
    ar_list a = LI(1, 2, 3);
    CHECK(a.b->rc == 1);
    ar_list c = ar_list_retain(a);
    CHECK(a.b == c.b && a.b->rc == 2);
    li_push(&c, 4);
    CHECK(a.b != c.b && a.b->rc == 1 && c.b->rc == 1);
    CHECK_LI(a, 1, 2, 3);
    CHECK_LI(c, 1, 2, 3, 4);
    ar_list d = ar_list_retain(a);
    *(int64_t *)ar_list_mut(&d, 1, 8, NULL, 0) = 99;
    CHECK_LI(a, 1, 2, 3);
    CHECK_LI(d, 1, 99, 3);
    CHECK(a.b->rc == 1 && d.b->rc == 1);
    ar_list e = ar_list_retain(a);
    *(int64_t *)ar_list_mut(&a, -1, 8, NULL, 0) = 77; /* mutate the original this time */
    CHECK_LI(a, 1, 2, 77);
    CHECK_LI(e, 1, 2, 3);
    CHECK(e.b->rc == 1);
    /* mutate in place when unshared */
    ar_lbuf *before = a.b;
    *(int64_t *)ar_list_mut(&a, 0, 8, NULL, 0) = 5;
    CHECK(a.b == before);
    /* shared push then both push */
    ar_list f = LI(10), g;
    g = ar_list_retain(f);
    li_push(&f, 11);
    li_push(&g, 12);
    CHECK_LI(f, 10, 11);
    CHECK_LI(g, 10, 12);
    /* retain of an empty list */
    ar_list z = ar_list_retain((ar_list){0});
    li_push(&z, 1);
    CHECK_LI(z, 1);
    /* shared with extra capacity: push on a shorter-len alias must not clobber */
    ar_list h = {0};
    for (int i = 0; i < 20; i++) li_push(&h, i);
    ar_list h2 = ar_list_retain(h);
    int64_t tmp;
    CHECK(ar_list_pop(&h2, &tmp, 8, NULL) && tmp == 19);
    li_push(&h2, 1000);
    CHECK(li_at(h, 19) == 19 && h.len == 20);
    CHECK(li_at(h2, 19) == 1000 && h2.len == 20);

    /* pop */
    ar_list p = LI(1, 2, 3);
    CHECK(ar_list_pop(&p, &tmp, 8, NULL) && tmp == 3 && p.len == 2);
    CHECK(ar_list_pop(&p, &tmp, 8, NULL) && tmp == 2);
    CHECK(ar_list_pop(&p, &tmp, 8, NULL) && tmp == 1);
    CHECK(!ar_list_pop(&p, &tmp, 8, NULL) && p.len == 0);
    ar_list pe = {0};
    CHECK(!ar_list_pop(&pe, &tmp, 8, NULL));
    li_push(&p, 7);
    CHECK_LI(p, 7);

    /* clear */
    ar_list cl = LI(1, 2, 3);
    ar_list cl2 = ar_list_retain(cl);
    ar_list_clear(&cl);
    CHECK(cl.len == 0 && cl2.len == 3 && cl2.b->rc == 1);
    li_push(&cl, 9);
    CHECK_LI(cl, 9);
    CHECK_LI(cl2, 1, 2, 3);
    ar_list_clear(&cl2);
    CHECK(cl2.len == 0);
    li_push(&cl2, 4);
    CHECK_LI(cl2, 4);
    ar_list_clear(&pe);
    CHECK(pe.len == 0);

    /* slice */
    ar_list r10 = ar_range(0, 10, 1, 0);
    CHECK_LI(ar_list_slice(r10, true, 2, true, 5, 8, NULL), 2, 3, 4);
    CHECK_LI(ar_list_slice(r10, true, -3, false, 0, 8, NULL), 7, 8, 9);
    CHECK_LI(ar_list_slice(r10, false, 0, true, -8, 8, NULL), 0, 1);
    CHECK_LI(ar_list_slice(r10, true, -100, true, 100, 8, NULL), 0, 1, 2, 3, 4, 5, 6, 7, 8, 9);
    CHECK_LI(ar_list_slice(r10, false, 0, false, 0, 8, NULL), 0, 1, 2, 3, 4, 5, 6, 7, 8, 9);
    CHECK_EMPTY_LI(ar_list_slice(r10, true, 5, true, 2, 8, NULL));
    CHECK_EMPTY_LI(ar_list_slice(r10, true, 50, false, 0, 8, NULL));
    CHECK_EMPTY_LI(ar_list_slice(r10, false, 0, true, -50, 8, NULL));
    CHECK_EMPTY_LI(ar_list_slice(r10, true, -50, true, -40, 8, NULL));
    CHECK_EMPTY_LI(ar_list_slice((ar_list){0}, true, 0, true, 3, 8, NULL));
    CHECK_LI(ar_list_slice(r10, true, -2, true, -1, 8, NULL), 8);
    CHECK_LI(ar_list_slice(r10, true, 9, true, INT64_MAX, 8, NULL), 9);
    CHECK_LI(ar_list_slice(r10, true, INT64_MIN, true, 2, 8, NULL), 0, 1);

    /* concat */
    ar_list c1 = LI(1, 2), c2 = LI(3);
    CHECK_LI(ar_list_concat(c1, c2, 8, NULL), 1, 2, 3);
    CHECK_LI(ar_list_concat(c1, (ar_list){0}, 8, NULL), 1, 2);
    CHECK_LI(ar_list_concat((ar_list){0}, c2, 8, NULL), 3);
    CHECK(ar_list_concat((ar_list){0}, (ar_list){0}, 8, NULL).len == 0);
    ar_list cc = ar_list_concat(c1, (ar_list){0}, 8, NULL);
    li_push(&cc, 100);
    CHECK_LI(c1, 1, 2); /* concat result shares buffer; push must copy */

    /* reversed */
    CHECK_LI(ar_list_reversed(LI(1, 2, 3), 8, NULL), 3, 2, 1);
    CHECK(ar_list_reversed((ar_list){0}, 8, NULL).len == 0);
    CHECK_LI(ar_list_reversed(LI(5), 8, NULL), 5);

    /* flatten */
    ar_list xss = {0};
    ar_list x1 = LI(1, 2), x2 = {0}, x3 = LI(3);
    ar_list_push(&xss, &x1, sizeof(ar_list), NULL);
    ar_list_push(&xss, &x2, sizeof(ar_list), NULL);
    ar_list_push(&xss, &x3, sizeof(ar_list), NULL);
    CHECK_LI(ar_list_flatten(xss, 8, NULL), 1, 2, 3);
    CHECK(ar_list_flatten((ar_list){0}, 8, NULL).len == 0);

    /* chunk */
    ar_list ch = ar_list_chunk(ar_range(0, 7, 1, 0), 3, 8, NULL, 0);
    CHECK(ch.len == 3);
    CHECK_LI(AR_LDATA(ch, ar_list)[0], 0, 1, 2);
    CHECK_LI(AR_LDATA(ch, ar_list)[1], 3, 4, 5);
    CHECK_LI(AR_LDATA(ch, ar_list)[2], 6);
    CHECK(ar_list_chunk(ar_range(0, 6, 1, 0), 3, 8, NULL, 0).len == 2);
    CHECK(ar_list_chunk((ar_list){0}, 3, 8, NULL, 0).len == 0);
    ar_list chb = ar_list_chunk(ar_range(0, 5, 1, 0), INT64_MAX, 8, NULL, 0);
    CHECK(chb.len == 1 && AR_LDATA(chb, ar_list)[0].len == 5);
    ar_list ch1 = ar_list_chunk(ar_range(0, 3, 1, 0), 1, 8, NULL, 0);
    CHECK(ch1.len == 3 && AR_LDATA(ch1, ar_list)[2].len == 1);

    /* mask */
    ar_list mk = {0};
    bool bv[] = {true, false, true, false};
    for (int i = 0; i < 4; i++) ar_list_push(&mk, &bv[i], sizeof(bool), NULL);
    CHECK_LI(ar_list_mask(LI(10, 20, 30, 40), mk, 8, NULL, 0), 10, 30);
    ar_list mk0 = {0};
    bool fb = false;
    ar_list_push(&mk0, &fb, 1, NULL);
    CHECK(ar_list_mask(LI(1), mk0, 8, NULL, 0).len == 0);
    CHECK(ar_list_mask((ar_list){0}, (ar_list){0}, 8, NULL, 0).len == 0);

    /* range */
    CHECK_LI(ar_range(0, 5, 1, 0), 0, 1, 2, 3, 4);
    CHECK_LI(ar_range(0, 10, 3, 0), 0, 3, 6, 9);
    CHECK_LI(ar_range(5, 0, -2, 0), 5, 3, 1);
    CHECK_LI(ar_range(5, 0, -1, 0), 5, 4, 3, 2, 1);
    CHECK_EMPTY_LI(ar_range(5, 5, 1, 0));
    CHECK_EMPTY_LI(ar_range(5, 0, 1, 0));
    CHECK_EMPTY_LI(ar_range(0, 5, -1, 0));
    CHECK_LI(ar_range(-3, 0, 1, 0), -3, -2, -1);
    CHECK_LI(ar_range(0, 1, 100, 0), 0);
    CHECK(ar_range(INT64_MIN, INT64_MAX, INT64_MAX, 0).len == 3);
    CHECK_LI(ar_range(INT64_MAX - 2, INT64_MAX, 1, 0), INT64_MAX - 2, INT64_MAX - 1);
    CHECK_LI(ar_range(0, INT64_MIN, INT64_MIN, 0), 0);
    CHECK(ar_range(INT64_MAX, INT64_MIN, INT64_MIN, 0).len == 2);

    /* linspace */
    ar_list ls = ar_linspace(0, 1, 5);
    CHECK(ls.len == 5 && AR_LDATA(ls, double)[0] == 0 && AR_LDATA(ls, double)[4] == 1);
    CHECK_NEAR(AR_LDATA(ls, double)[1], 0.25);
    ar_list ls1 = ar_linspace(3, 9, 1);
    CHECK(ls1.len == 1 && AR_LDATA(ls1, double)[0] == 3);
    CHECK(ar_linspace(0, 1, 0).len == 0);
    CHECK(ar_linspace(0, 1, -4).len == 0);
    ar_list ls2 = ar_linspace(1, 2, 2);
    CHECK(ls2.len == 2 && AR_LDATA(ls2, double)[1] == 2);

    /* shuffled */
    ar_seed(7);
    ar_list base = ar_range(0, 200, 1, 0);
    ar_list sh = ar_list_shuffled(base, 8, NULL);
    CHECK(sh.len == 200 && sh.b != base.b);
    bool moved = false;
    int64_t sum = 0;
    for (int64_t i = 0; i < 200; i++) { sum += li_at(sh, i); if (li_at(sh, i) != i) moved = true; }
    CHECK(moved && sum == 199 * 200 / 2);
    ar_list su = ar_sorted(sh, AR_INT, false);
    CHECK(li_eq(su, 200, AR_LDATA(base, int64_t)));
    CHECK(ar_list_shuffled((ar_list){0}, 8, NULL).len == 0);
    CHECK_LI(ar_list_shuffled(LI(5), 8, NULL), 5);
    /* shuffle of big elements (> 256 bytes, heap temp) */
    { typedef struct { char c[300]; } big_t; big_t bt[3]; memset(bt, 0, sizeof bt);
      ar_list bl = {0};
      for (int i = 0; i < 3; i++) { bt[i].c[0] = (char)(i + 1); ar_list_push(&bl, &bt[i], sizeof(big_t), NULL); }
      ar_list bs = ar_list_shuffled(bl, sizeof(big_t), NULL);
      int tot = 0;
      for (int i = 0; i < 3; i++) tot += ((big_t *)(void *)(bs.b + 1))[i].c[0];
      CHECK(bs.len == 3 && tot == 6); }

    ar_same_len(3, 3, 0);
    CHECK(true);
}

static int retain_calls;
static void count_retain(void *p) { (void)p; retain_calls++; }
static void test_retain_hooks(void) {
    ar_list l = {0};
    int64_t v = 1;
    retain_calls = 0;
    ar_list_push(&l, &v, 8, count_retain);
    ar_list s = ar_list_retain(l);
    ar_list_push(&s, &v, 8, count_retain); /* copy of 1 element -> 1 retain */
    CHECK(retain_calls == 1);
    retain_calls = 0;
    ar_list sl = ar_list_slice(s, false, 0, false, 0, 8, count_retain);
    CHECK(retain_calls == 2 && sl.len == 2);
    retain_calls = 0;
    (void)ar_list_reversed(s, 8, count_retain);
    CHECK(retain_calls == 2);
    retain_calls = 0;
    (void)ar_list_concat(l, s, 8, count_retain);
    CHECK(retain_calls == 3);
    int64_t out;
    retain_calls = 0;
    CHECK(ar_list_pop(&s, &out, 8, count_retain) && retain_calls == 1);
}

/* ---- sorting ---- */
typedef struct { int64_t id; } pt;
static void test_sorting(void) {
    ar_list a = LI(5, 2, 9, 2, -1, 0);
    CHECK_LI(ar_sorted(a, AR_INT, false), -1, 0, 2, 2, 5, 9);
    CHECK_LI(ar_sorted(a, AR_INT, true), 9, 5, 2, 2, 0, -1);
    CHECK_LI(a, 5, 2, 9, 2, -1, 0); /* input untouched */
    CHECK(ar_sorted((ar_list){0}, AR_INT, false).len == 0);
    CHECK_LI(ar_sorted(LI(INT64_MAX, INT64_MIN, 0), AR_INT, false), INT64_MIN, 0, INT64_MAX);

    ar_list f = LF(3.5, -1.0, 2.25, 0.0, -0.5);
    ar_list fs = ar_sorted(f, AR_FLOAT, false);
    double ef[] = {-1.0, -0.5, 0.0, 2.25, 3.5};
    bool okf = fs.len == 5;
    for (int i = 0; i < 5 && okf; i++) okf = AR_LDATA(fs, double)[i] == ef[i];
    CHECK(okf);
    fs = ar_sorted(f, AR_FLOAT, true);
    CHECK(AR_LDATA(fs, double)[0] == 3.5 && AR_LDATA(fs, double)[4] == -1.0);

    ar_list s = LS("pear", "apple", "fig", "apple", "", "Zed");
    ar_list ss = ar_sorted(s, AR_STR, false);
    CHECK_LS(ss, "", "Zed", "apple", "apple", "fig", "pear");
    ss = ar_sorted(s, AR_STR, true);
    CHECK_LS(ss, "pear", "fig", "apple", "apple", "Zed", "");

    ar_list bl = {0};
    bool bb[] = {true, false, true, false};
    for (int i = 0; i < 4; i++) ar_list_push(&bl, &bb[i], 1, NULL);
    ar_list bs = ar_sorted(bl, AR_BOOL, false);
    CHECK(bs.len == 4 && !AR_LDATA(bs, bool)[0] && !AR_LDATA(bs, bool)[1] && AR_LDATA(bs, bool)[2] && AR_LDATA(bs, bool)[3]);

    /* sort_by: stability */
    ar_list ids = LI(0, 1, 2, 3, 4, 5), keys = LI(1, 0, 1, 0, 1, 0);
    CHECK_LI(ar_sort_by(ids, keys, AR_INT, false, 8, NULL), 1, 3, 5, 0, 2, 4);
    CHECK_LI(ar_sort_by(ids, keys, AR_INT, true, 8, NULL), 0, 2, 4, 1, 3, 5);
    /* stability on the merge path (n > 16) */
    ar_list bi = {0}, bk = {0};
    for (int64_t i = 0; i < 2000; i++) { li_push(&bi, i); li_push(&bk, (i * 7) % 11); }
    for (int desc = 0; desc < 2; desc++) {
        ar_list out = ar_sort_by(bi, bk, AR_INT, desc, 8, NULL);
        bool stable = out.len == 2000;
        for (int64_t i = 1; i < out.len && stable; i++) {
            int64_t k0 = (li_at(out, i - 1) * 7) % 11, k1 = (li_at(out, i) * 7) % 11;
            if (desc ? k0 < k1 : k0 > k1) stable = false;
            if (k0 == k1 && li_at(out, i - 1) > li_at(out, i)) stable = false;
        }
        CHECK(stable);
    }
    /* sort struct elements by string keys */
    ar_list recs = {0};
    ar_list names = LS("c", "a", "b");
    for (int64_t i = 0; i < 3; i++) { pt p = {i}; ar_list_push(&recs, &p, sizeof p, NULL); }
    ar_list sr = ar_sort_by(recs, names, AR_STR, false, sizeof(pt), NULL);
    CHECK(sr.len == 3 && AR_LDATA(sr, pt)[0].id == 1 && AR_LDATA(sr, pt)[1].id == 2 && AR_LDATA(sr, pt)[2].id == 0);
    CHECK(ar_sort_by((ar_list){0}, (ar_list){0}, AR_INT, false, 8, NULL).len == 0);
    /* big sort + already-sorted/reverse patterns */
    ar_list big = {0};
    ar_seed(3);
    for (int i = 0; i < 5000; i++) li_push(&big, ar_random_int(-1000, 1000, 0));
    ar_list bsorted = ar_sorted(big, AR_INT, false);
    bool ordered = bsorted.len == 5000;
    for (int64_t i = 1; i < bsorted.len; i++) if (li_at(bsorted, i - 1) > li_at(bsorted, i)) ordered = false;
    CHECK(ordered);
    ar_list rev = ar_range(3000, 0, -1, 0);
    CHECK(li_at(ar_sorted(rev, AR_INT, false), 0) == 1);
    CHECK(li_at(ar_sorted(ar_sorted(rev, AR_INT, false), AR_INT, false), 2999) == 3000);

    /* index_of */
    int64_t needle = 2;
    CHECK(ar_index_of(a, &needle, AR_INT) == 1);
    needle = 100;
    CHECK(ar_index_of(a, &needle, AR_INT) == -1);
    CHECK(ar_index_of((ar_list){0}, &needle, AR_INT) == -1);
    ar_str ns = S("fig");
    CHECK(ar_index_of(s, &ns, AR_STR) == 2);
    ns = S("nope");
    CHECK(ar_index_of(s, &ns, AR_STR) == -1);
    double nd = 2.25;
    CHECK(ar_index_of(f, &nd, AR_FLOAT) == 2);

    /* argext */
    CHECK(ar_argext(a, AR_INT, true) == 2);
    CHECK(ar_argext(a, AR_INT, false) == 4);
    CHECK(ar_argext(LI(3, 3, 3), AR_INT, true) == 0); /* first wins on ties */
    CHECK(ar_argext(LI(3, 3, 3), AR_INT, false) == 0);
    CHECK(ar_argext((ar_list){0}, AR_INT, true) == -1);
    CHECK(ar_argext(f, AR_FLOAT, true) == 0 && ar_argext(f, AR_FLOAT, false) == 1);
    CHECK(ar_argext(s, AR_STR, true) == 0 && ar_argext(s, AR_STR, false) == 4);

    /* unique */
    CHECK_LI(ar_unique(LI(3, 1, 3, 2, 1, 3), AR_INT), 3, 1, 2);
    CHECK(ar_unique((ar_list){0}, AR_INT).len == 0);
    CHECK_LS(ar_unique(LS("b", "a", "b", "", "a", ""), AR_STR), "b", "a", "");
    ar_list uf = ar_unique(LF(1.5, 2.5, 1.5, 0.0, 2.5, -0.0), AR_FLOAT);
    CHECK(uf.len == 3 && AR_LDATA(uf, double)[0] == 1.5 && AR_LDATA(uf, double)[1] == 2.5 && AR_LDATA(uf, double)[2] == 0.0);
    ar_list ub = {0};
    bool tf[] = {true, true, false, true};
    for (int i = 0; i < 4; i++) ar_list_push(&ub, &tf[i], 1, NULL);
    ar_list ubo = ar_unique(ub, AR_BOOL);
    CHECK(ubo.len == 2 && AR_LDATA(ubo, bool)[0] && !AR_LDATA(ubo, bool)[1]);
    ar_list ubig = {0};
    for (int64_t i = 0; i < 10000; i++) li_push(&ubig, i % 1234);
    CHECK(ar_unique(ubig, AR_INT).len == 1234);
}

/* ---- maps ---- */
static void test_maps(void) {
    ar_mapdesc di = {AR_INT, sizeof(int64_t), NULL};
    ar_mapdesc ds = {AR_STR, sizeof(int64_t), NULL};
    ar_map m = {0};
    CHECK(ar_map_len(m) == 0);
    int64_t k = 5;
    CHECK(ar_map_get(m, &k, &di) == NULL);
    CHECK(!ar_map_remove(&m, &k, &di));
    CHECK(ar_map_keys(m, &di).len == 0 && ar_map_values(m, &di).len == 0);
    *(int64_t *)ar_map_slot(&m, &k, &di) = 50;
    CHECK(ar_map_len(m) == 1 && *(int64_t *)ar_map_get(m, &k, &di) == 50);
    CHECK(*(int64_t *)ar_map_slot(&m, &k, &di) == 50); /* existing key: same slot, value kept */
    *(int64_t *)ar_map_slot(&m, &k, &di) += 1;
    CHECK(*(int64_t *)ar_map_get(m, &k, &di) == 51 && ar_map_len(m) == 1);
    int64_t k0 = 0, kn = -1, kmin = INT64_MIN;
    *(int64_t *)ar_map_slot(&m, &k0, &di) = 1;
    *(int64_t *)ar_map_slot(&m, &kn, &di) = 2;
    *(int64_t *)ar_map_slot(&m, &kmin, &di) = 3;
    CHECK(ar_map_len(m) == 4);
    CHECK(*(int64_t *)ar_map_get(m, &kmin, &di) == 3 && *(int64_t *)ar_map_get(m, &k0, &di) == 1);
    CHECK(ar_map_remove(&m, &k, &di) && !ar_map_remove(&m, &k, &di));
    CHECK(ar_map_get(m, &k, &di) == NULL && ar_map_len(m) == 3);
    ar_list keys = ar_map_keys(m, &di);
    CHECK_LI(keys, 0, -1, INT64_MIN);
    CHECK_LI(ar_map_values(m, &di), 1, 2, 3);
    /* removed key re-inserted goes to the end with a fresh (zero) value */
    ar_map_slot(&m, &k, &di);
    CHECK(*(int64_t *)ar_map_get(m, &k, &di) == 0);
    CHECK_LI(ar_map_keys(m, &di), 0, -1, INT64_MIN, 5);

    /* many keys: growth, removes, order */
    ar_map big = {0};
    const int64_t N = 10000;
    for (int64_t i = 0; i < N; i++) { int64_t key = i * 3; *(int64_t *)ar_map_slot(&big, &key, &di) = i; }
    CHECK(ar_map_len(big) == N);
    bool ok = true;
    for (int64_t i = 0; i < N; i++) { int64_t key = i * 3; int64_t *v = ar_map_get(big, &key, &di); if (!v || *v != i) ok = false; }
    CHECK(ok);
    { int64_t miss = 1; CHECK(ar_map_get(big, &miss, &di) == NULL); }
    for (int64_t i = 0; i < N; i += 2) { int64_t key = i * 3; if (!ar_map_remove(&big, &key, &di)) ok = false; }
    CHECK(ok && ar_map_len(big) == N / 2);
    ar_list bk = ar_map_keys(big, &di);
    ok = bk.len == N / 2;
    for (int64_t i = 0; i < bk.len && ok; i++) ok = li_at(bk, i) == (2 * i + 1) * 3;
    CHECK(ok);
    /* keys survive a growth after removals, order stays insertion order */
    for (int64_t i = 0; i < N; i += 2) { int64_t key = i * 3; *(int64_t *)ar_map_slot(&big, &key, &di) = -i; }
    for (int64_t i = N; i < N + 5000; i++) { int64_t key = i * 3; *(int64_t *)ar_map_slot(&big, &key, &di) = i; }
    CHECK(ar_map_len(big) == N + 5000);
    bk = ar_map_keys(big, &di);
    ok = bk.len == N + 5000;
    for (int64_t i = 0; i < N / 2 && ok; i++) ok = li_at(bk, i) == (2 * i + 1) * 3;
    for (int64_t i = 0; i < N / 2 && ok; i++) ok = li_at(bk, N / 2 + i) == (2 * i) * 3;
    for (int64_t i = 0; i < 5000 && ok; i++) ok = li_at(bk, N + i) == (N + i) * 3;
    CHECK(ok);
    { int64_t key = 6; CHECK(*(int64_t *)ar_map_get(big, &key, &di) == -2); }
    /* churn: repeated insert/remove of the same key must not blow up */
    ar_map churn = {0};
    for (int i = 0; i < 100000; i++) { int64_t key = i % 7; ar_map_slot(&churn, &key, &di); if (i % 3 == 0) ar_map_remove(&churn, &key, &di); }
    CHECK(ar_map_len(churn) <= 7);
    for (int i = 0; i < 7; i++) { int64_t key = i; ar_map_remove(&churn, &key, &di); }
    CHECK(ar_map_len(churn) == 0 && ar_map_keys(churn, &di).len == 0);
    { int64_t key = 3; *(int64_t *)ar_map_slot(&churn, &key, &di) = 9; CHECK(*(int64_t *)ar_map_get(churn, &key, &di) == 9); }

    /* COW */
    ar_map a = {0};
    for (int64_t i = 0; i < 20; i++) *(int64_t *)ar_map_slot(&a, &i, &di) = i;
    ar_map b = ar_map_retain(a);
    CHECK(a.b == b.b && a.b->rc == 2);
    { int64_t key = 3; *(int64_t *)ar_map_slot(&b, &key, &di) = 333; }
    CHECK(a.b != b.b && a.b->rc == 1 && b.b->rc == 1);
    { int64_t key = 3; CHECK(*(int64_t *)ar_map_get(a, &key, &di) == 3 && *(int64_t *)ar_map_get(b, &key, &di) == 333); }
    ar_map c = ar_map_retain(a);
    { int64_t key = 4; CHECK(ar_map_remove(&c, &key, &di)); CHECK(ar_map_get(a, &key, &di) != NULL && ar_map_get(c, &key, &di) == NULL); }
    CHECK(ar_map_len(a) == 20 && ar_map_len(c) == 19);
    ar_map d = ar_map_retain(a);
    { int64_t key = 4000; ar_map_slot(&d, &key, &di); CHECK(ar_map_len(a) == 20 && ar_map_len(d) == 21 && ar_map_get(a, &key, &di) == NULL); }
    ar_map e = ar_map_retain(a);
    { int64_t key = 999; CHECK(!ar_map_remove(&e, &key, &di)); CHECK(e.b == a.b && a.b->rc == 2); } /* no-op remove must not copy */
    ar_map ee = ar_map_retain(a);
    ar_map_slot(&a, &(int64_t){7}, &di); /* mutate the original while shared */
    CHECK(ar_map_len(ee) == 20);

    /* string keys */
    ar_map sm = {0};
    const char *words[] = {"alpha", "beta", "gamma", "", "delta"};
    for (int i = 0; i < 5; i++) { ar_str key = ST(words[i]); *(int64_t *)ar_map_slot(&sm, &key, &ds) = i; }
    { ar_str key = ST("gamma"); CHECK(*(int64_t *)ar_map_get(sm, &key, &ds) == 2); }
    { ar_str key = S(""); CHECK(*(int64_t *)ar_map_get(sm, &key, &ds) == 3); }
    { ar_str key = S("nope"); CHECK(ar_map_get(sm, &key, &ds) == NULL); }
    { char tmpb[] = "beta"; ar_str key = AR_STR(tmpb, 4); CHECK(*(int64_t *)ar_map_get(sm, &key, &ds) == 1); } /* hash by content */
    { ar_str key = ST("beta"); CHECK(ar_map_remove(&sm, &key, &ds)); }
    CHECK_LS(ar_map_keys(sm, &ds), "alpha", "gamma", "", "delta");
    CHECK_LI(ar_map_values(sm, &ds), 0, 2, 3, 4);
    ar_map sbig = {0};
    for (int64_t i = 0; i < 10000; i++) {
        char buf[32];
        int n = snprintf(buf, sizeof buf, "key%lld", (long long)i);
        ar_str key = ar_copy_buf(buf, n);
        *(int64_t *)ar_map_slot(&sbig, &key, &ds) = i;
    }
    CHECK(ar_map_len(sbig) == 10000);
    ok = true;
    ar_list sk = ar_map_keys(sbig, &ds);
    for (int64_t i = 0; i < 10000 && ok; i += 97) {
        char buf[32];
        int n = snprintf(buf, sizeof buf, "key%lld", (long long)i);
        ar_str key = AR_STR(buf, n);
        int64_t *v = ar_map_get(sbig, &key, &ds);
        ok = v && *v == i && ar_str_eq(AR_LDATA(sk, ar_str)[i], key);
    }
    CHECK(ok);

    /* value retain hook on COW copy */
    ar_mapdesc dr = {AR_INT, sizeof(int64_t), count_retain};
    ar_map rm = {0};
    for (int64_t i = 0; i < 3; i++) *(int64_t *)ar_map_slot(&rm, &i, &dr) = i;
    retain_calls = 0;
    ar_map rm2 = ar_map_retain(rm);
    { int64_t key = 9; ar_map_slot(&rm2, &key, &dr); }
    CHECK(retain_calls == 3);
    retain_calls = 0;
    (void)ar_map_values(rm, &dr);
    CHECK(retain_calls == 3);
}

/* ---- text ---- */
static void test_text(void) {
    CHECK_STR(ar_upper(S("abcXYZ019 é")), "ABCXYZ019 é");
    CHECK_STR(ar_lower(S("ABCxyz019 É")), "abcxyz019 É");
    CHECK_STR(ar_upper(S("")), "");
    CHECK_STR(ar_trim(S("  \t\n hi there \r\n")), "hi there");
    CHECK_STR(ar_trim(S("   ")), "");
    CHECK_STR(ar_trim(S("")), "");
    CHECK_STR(ar_trim(S("x")), "x");

    CHECK_LS(ar_split(S("a,b,c"), S(",")), "a", "b", "c");
    CHECK_LS(ar_split(S("a,,b,"), S(",")), "a", "", "b", "");
    CHECK_LS(ar_split(S(",,"), S(",")), "", "", "");
    CHECK_LS(ar_split(S(""), S(",")), "");
    CHECK_LS(ar_split(S("abc"), S(",")), "abc");
    CHECK_LS(ar_split(S("a--b---c"), S("--")), "a", "b", "-c");
    CHECK_LS(ar_split(S("héy"), S("")), "h", "é", "y");
    CHECK(ar_split(S(""), S("")).len == 0);
    CHECK_LS(ar_split(S("aXXXb"), S("XX")), "a", "Xb");
    CHECK_LS(ar_split(S("a, b"), S(", ")), "a", "b");
    CHECK_LS(ar_chars(S("a€😀")), "a", "€", "😀");
    ar_list tr = ar_chars(AR_STR("a\xE2\x82", 3)); /* truncated multibyte tail must stay in bounds */
    CHECK(tr.len == 2 && AR_LDATA(tr, ar_str)[1].len == 2);

    CHECK_LS(ar_words(S("  hello   big\tworld\n ")), "hello", "big", "world");
    CHECK(ar_words(S("   ")).len == 0 && ar_words(S("")).len == 0);
    CHECK_LS(ar_words(S("one")), "one");

    CHECK_LS(ar_lines(S("a\nb\nc")), "a", "b", "c");
    CHECK_LS(ar_lines(S("a\nb\n")), "a", "b");
    CHECK_LS(ar_lines(S("a\r\nb\r\n")), "a", "b");
    CHECK_LS(ar_lines(S("a\n\nb")), "a", "", "b");
    CHECK_LS(ar_lines(S("\n")), "");
    CHECK_LS(ar_lines(S("\n\n")), "", "");
    CHECK(ar_lines(S("")).len == 0);
    CHECK_LS(ar_lines(S("x\r")), "x");
    CHECK_LS(ar_lines(S("a\r\n\r\nb")), "a", "", "b");

    CHECK_STR(ar_join(LS("a", "b", "c"), S(", ")), "a, b, c");
    CHECK_STR(ar_join(LS("a"), S(", ")), "a");
    CHECK_STR(ar_join((ar_list){0}, S(", ")), "");
    CHECK_STR(ar_join(LS("a", "", "b"), S("")), "ab");

    CHECK(ar_contains_str(S("hello"), S("ell")) && !ar_contains_str(S("hello"), S("elx")));
    CHECK(ar_contains_str(S("hello"), S("")) && ar_contains_str(S(""), S("")));
    CHECK(!ar_contains_str(S(""), S("a")) && !ar_contains_str(S("ab"), S("abc")));
    CHECK(ar_contains_str(S("hello"), S("o")) && ar_contains_str(S("hello"), S("h")));
    CHECK(ar_starts_with(S("hello"), S("he")) && !ar_starts_with(S("hello"), S("lo")) && ar_starts_with(S("hello"), S("")));
    CHECK(ar_starts_with((ar_str){0}, (ar_str){0}) && !ar_starts_with(S("a"), S("ab")));
    CHECK(ar_ends_with(S("hello"), S("lo")) && !ar_ends_with(S("hello"), S("he")) && ar_ends_with(S("hello"), S("")));
    CHECK(ar_ends_with((ar_str){0}, (ar_str){0}) && !ar_ends_with(S("a"), S("ba")));

    CHECK_STR(ar_replace(S("a-b-c"), S("-"), S("+")), "a+b+c");
    CHECK_STR(ar_replace(S("aaa"), S("a"), S("")), "");
    CHECK_STR(ar_replace(S("aaa"), S("aa"), S("b")), "ba");
    CHECK_STR(ar_replace(S("abc"), S(""), S("x")), "abc");
    CHECK_STR(ar_replace(S("abc"), S("z"), S("x")), "abc");
    CHECK_STR(ar_replace(S("abc"), S("abc"), S("xyzxyz")), "xyzxyz");
    CHECK_STR(ar_replace(S(""), S("a"), S("b")), "");
    CHECK_STR(ar_replace(S("héllo"), S("é"), S("e")), "hello");

    opt_int f = ar_find_str(S("héllo"), S("llo"));
    CHECK(f.has && f.val == 2);
    f = ar_find_str(S("héllo"), S("é"));
    CHECK(f.has && f.val == 1);
    f = ar_find_str(S("héllo"), S("h"));
    CHECK(f.has && f.val == 0);
    f = ar_find_str(S("héllo"), S("z"));
    CHECK(!f.has);
    f = ar_find_str(S("héllo"), S(""));
    CHECK(f.has && f.val == 0);
    f = ar_find_str(S("€€x"), S("x"));
    CHECK(f.has && f.val == 2);
    CHECK(!ar_find_str(S(""), S("a")).has);
    CHECK(ar_find_bytes(S("abcabc"), S("c"), 3) == 5 && ar_find_bytes(S("abc"), S("c"), 3) == -1 && ar_find_bytes(S("abc"), S(""), 3) == 3);
    CHECK(ar_find_bytes(S("aab"), S("ab"), 0) == 1 && ar_find_bytes(S("aaa"), S("aaaa"), 0) == -1);

    CHECK_STR(ar_repeat(S("ab"), 3), "ababab");
    CHECK_STR(ar_repeat(S("ab"), 0), "");
    CHECK_STR(ar_repeat(S("ab"), -2), "");
    CHECK_STR(ar_repeat(S(""), 5), "");

    CHECK_STR(ar_str_reverse(S("héllo")), "olléh");
    CHECK_STR(ar_str_reverse(S("a😀€")), "€😀a");
    CHECK_STR(ar_str_reverse(S("")), "");
    CHECK_STR(ar_str_reverse(S("x")), "x");

    CHECK(ar_str_len(S("héllo")) == 5 && ar_str_len(S("")) == 0 && ar_str_len(S("😀😀")) == 2);
    CHECK_STR(ar_str_at(S("héllo"), 1, 0), "é");
    CHECK_STR(ar_str_at(S("héllo"), -1, 0), "o");
    CHECK_STR(ar_str_at(S("héllo"), 0, 0), "h");
    CHECK_STR(ar_str_at(S("a😀b"), 1, 0), "😀");
    CHECK_STR(ar_str_at(S("a😀b"), 2, 0), "b");
    CHECK_STR(ar_str_slice(S("héllo"), true, 1, true, 3), "él");
    CHECK_STR(ar_str_slice(S("héllo"), true, -3, false, 0), "llo");
    CHECK_STR(ar_str_slice(S("héllo"), false, 0, true, -1), "héll");
    CHECK_STR(ar_str_slice(S("héllo"), true, -100, true, 100), "héllo");
    CHECK_STR(ar_str_slice(S("héllo"), true, 3, true, 1), "");
    CHECK_STR(ar_str_slice(S("héllo"), true, 10, false, 0), "");
    CHECK_STR(ar_str_slice(S("héllo"), true, 0, true, 0), "");
    CHECK_STR(ar_str_slice(S("😀a😀"), true, 1, true, 2), "a");
    CHECK_STR(ar_str_slice(S(""), true, 0, true, 5), "");
    CHECK_STR(ar_str_slice(S("abc"), true, INT64_MIN, true, INT64_MAX), "abc");

    CHECK_STR(ar_pad(S("ab"), 5, S("."), true), "...ab");
    CHECK_STR(ar_pad(S("ab"), 5, S("."), false), "ab...");
    CHECK_STR(ar_pad(S("abcdef"), 3, S("."), true), "abcdef");
    CHECK_STR(ar_pad(S("é"), 3, S("0"), true), "00é");
    CHECK_STR(ar_pad(S("ab"), 4, S(""), true), "ab");
    CHECK_STR(ar_pad(S(""), 3, S("x"), false), "xxx");
    CHECK_STR(ar_pad(S("ab"), -5, S("x"), false), "ab");

    CHECK(ar_ord(S("A"), 0) == 65 && ar_ord(S("é"), 0) == 0xE9 && ar_ord(S("€"), 0) == 0x20AC && ar_ord(S("😀"), 0) == 0x1F600);
    CHECK(ar_ord(S("abc"), 0) == 97);
    CHECK_STR(ar_chr(65), "A");
    CHECK_STR(ar_chr(0xE9), "é");
    CHECK_STR(ar_chr(0x20AC), "€");
    CHECK_STR(ar_chr(0x1F600), "😀");
    CHECK_STR(ar_chr(-1), "\xEF\xBF\xBD");
    CHECK_STR(ar_chr(0x110000), "\xEF\xBF\xBD");
    CHECK_STR(ar_chr(0xD800), "\xEF\xBF\xBD");
    CHECK(ar_chr(0).len == 1);
    for (int64_t cp = 1; cp < 0x10FFFF; cp += 997) {
        if (cp >= 0xD800 && cp <= 0xDFFF) continue;
        if (ar_ord(ar_chr(cp), 0) != cp) { CHECK(false); break; }
    }
    CHECK(true);

    CHECK_STR(ar_fixed(3.14159, 2), "3.14");
    CHECK_STR(ar_fixed(2.5, 0), "2");
    CHECK_STR(ar_fixed(3.5, 0), "4");
    CHECK_STR(ar_fixed(-1.005, 1), "-1.0");
    CHECK_STR(ar_fixed(1.0, 3), "1.000");
    CHECK_STR(ar_fixed(1.0, -4), "1");
    CHECK_STR(ar_fixed(0.1, 30), "0.100000000000000005551115123126");
    CHECK_STR(ar_fixed(1.0, 1000), "1.000000000000000000000000000000");
    ar_str huge = ar_fixed(1e300, 30);
    CHECK(huge.len == 301 + 1 + 30 && huge.ptr[0] == '1' && huge.ptr[huge.len - 1] == '0');
    huge = ar_fixed(-1.7976931348623157e308, 30);
    CHECK(huge.len == 1 + 309 + 1 + 30);
    CHECK_STR(ar_fixed(INFINITY, 2), "inf");

    /* parse_int */
    res_int p = ar_parse_int(S("42"));
    CHECK(p.ok && p.val == 42);
    p = ar_parse_int(S("  -17\n")); CHECK(p.ok && p.val == -17);
    p = ar_parse_int(S("+5")); CHECK(p.ok && p.val == 5);
    p = ar_parse_int(S("1_000_000")); CHECK(p.ok && p.val == 1000000);
    p = ar_parse_int(S("0")); CHECK(p.ok && p.val == 0);
    p = ar_parse_int(S("-0")); CHECK(p.ok && p.val == 0);
    p = ar_parse_int(S("007")); CHECK(p.ok && p.val == 7);
    p = ar_parse_int(S("9223372036854775807")); CHECK(p.ok && p.val == INT64_MAX);
    p = ar_parse_int(S("-9223372036854775808")); CHECK(p.ok && p.val == INT64_MIN);
    p = ar_parse_int(S("9223372036854775808")); CHECK(!p.ok);
    p = ar_parse_int(S("-9223372036854775809")); CHECK(!p.ok);
    p = ar_parse_int(S("99999999999999999999999")); CHECK(!p.ok);
    p = ar_parse_int(S("18446744073709551624")); CHECK(!p.ok); /* 2^64 + 8 must not wrap around */
    p = ar_parse_int(S("18446744073709551616")); CHECK(!p.ok);
    p = ar_parse_int(S("-18446744073709551620")); CHECK(!p.ok);
    p = ar_parse_int(S("00000000000000000000000000001")); CHECK(p.ok && p.val == 1);
    p = ar_parse_int(S("")); CHECK(!p.ok);
    p = ar_parse_int(S("   ")); CHECK(!p.ok);
    p = ar_parse_int(S("-")); CHECK(!p.ok);
    p = ar_parse_int(S("+")); CHECK(!p.ok);
    p = ar_parse_int(S("abc")); CHECK(!p.ok);
    p = ar_parse_int(S("12abc")); CHECK(!p.ok);
    p = ar_parse_int(S("1.5")); CHECK(!p.ok);
    p = ar_parse_int(S("--5")); CHECK(!p.ok);
    p = ar_parse_int(S("1 2")); CHECK(!p.ok);
    p = ar_parse_int(S("_")); CHECK(!p.ok);
    p = ar_parse_int(S("-_")); CHECK(!p.ok);
    p = ar_parse_int(S("0x10")); CHECK(!p.ok);
    CHECK_STR(ar_parse_int(S("zz")).err, "`zz` isn't a whole number");
    for (int i = 0; i < 100; i++) { /* fuzz round trip */
        int64_t v = (int64_t)ar_rand_u64();
        res_int r = ar_parse_int(ar_str_int(v));
        if (!r.ok || r.val != v) { CHECK(false); break; }
    }

    /* parse_float */
    res_float pf = ar_parse_float(S("3.5")); CHECK(pf.ok && pf.val == 3.5);
    pf = ar_parse_float(S(" -2e3 ")); CHECK(pf.ok && pf.val == -2000.0);
    pf = ar_parse_float(S("42")); CHECK(pf.ok && pf.val == 42.0);
    pf = ar_parse_float(S(".5")); CHECK(pf.ok && pf.val == 0.5);
    pf = ar_parse_float(S("5.")); CHECK(pf.ok && pf.val == 5.0);
    pf = ar_parse_float(S("1e-2")); CHECK(pf.ok && pf.val == 0.01);
    pf = ar_parse_float(S("")); CHECK(!pf.ok);
    pf = ar_parse_float(S("  ")); CHECK(!pf.ok);
    pf = ar_parse_float(S("abc")); CHECK(!pf.ok);
    pf = ar_parse_float(S("1.2.3")); CHECK(!pf.ok);
    pf = ar_parse_float(S("1.5x")); CHECK(!pf.ok);
    pf = ar_parse_float(S("0x10")); CHECK(!pf.ok);
    pf = ar_parse_float(S("nan")); CHECK(!pf.ok);
    pf = ar_parse_float(S("inf")); CHECK(!pf.ok);
    pf = ar_parse_float(S("e")); CHECK(!pf.ok);
    pf = ar_parse_float(S("-")); CHECK(!pf.ok);
    pf = ar_parse_float(AR_STR("1\0" "2", 3)); CHECK(!pf.ok); /* embedded NUL */
    ar_str longnum = ar_repeat(S("1"), 400);
    pf = ar_parse_float(longnum); CHECK(!pf.ok);
    CHECK(ar_is_number(S("12")) && ar_is_number(S("-1.5e3")) && !ar_is_number(S("x1")) && !ar_is_number(S("")));
    CHECK_STR(ar_parse_float(S("q")).err, "`q` isn't a number");

    /* base64 */
    CHECK_STR(ar_base64(S("")), "");
    CHECK_STR(ar_base64(S("f")), "Zg==");
    CHECK_STR(ar_base64(S("fo")), "Zm8=");
    CHECK_STR(ar_base64(S("foo")), "Zm9v");
    CHECK_STR(ar_base64(S("foob")), "Zm9vYg==");
    CHECK_STR(ar_base64(S("fooba")), "Zm9vYmE=");
    CHECK_STR(ar_base64(S("foobar")), "Zm9vYmFy");
    const char *plain[] = {"", "f", "fo", "foo", "foob", "fooba", "foobar", "héllo wörld"};
    for (int i = 0; i < 8; i++) {
        res_str r = ar_unbase64(ar_base64(ST(plain[i])));
        CHECK(r.ok && ar_str_eq(r.val, ST(plain[i])));
    }
    { res_str r = ar_unbase64(S("Zm9vYg")); CHECK(r.ok && ar_str_eq(r.val, S("foob"))); } /* padding optional */
    { res_str r = ar_unbase64(S("Zm9v\nYmFy\n")); CHECK(r.ok && ar_str_eq(r.val, S("foobar"))); }
    { res_str r = ar_unbase64(S("Zm9v!")); CHECK(!r.ok); }
    { res_str r = ar_unbase64(S("@@@@")); CHECK(!r.ok); }
    { res_str r = ar_unbase64(AR_STR("Zm9\0", 4)); CHECK(!r.ok); }
    { res_str r = ar_unbase64(S("Z")); CHECK(!r.ok); } /* a lone sextet carries no byte */
    { res_str r = ar_unbase64(S("Zm9vY")); CHECK(!r.ok); }
    { res_str r = ar_unbase64(S("")); CHECK(r.ok && r.val.len == 0); }
    { unsigned char bin[256]; for (int i = 0; i < 256; i++) bin[i] = (unsigned char)i;
      res_str r = ar_unbase64(ar_base64(AR_STR((char *)bin, 256))); CHECK(r.ok && r.val.len == 256 && memcmp(r.val.ptr, bin, 256) == 0); }
}

/* ---- data ---- */
static void test_data(void) {
    CHECK(ar_sum_i(LI(1, 2, 3)) == 6 && ar_sum_i((ar_list){0}) == 0);
    CHECK(ar_sum_i(LI(INT64_MAX, 1)) == INT64_MIN); /* wraps, no UB */
    CHECK(ar_prod_i(LI(2, 3, 4)) == 24 && ar_prod_i((ar_list){0}) == 1);
    CHECK(ar_prod_i(LI(INT64_MAX, 2)) == -2);
    CHECK(ar_prod_f(LF(1.5, 2.0)) == 3.0 && ar_prod_f((ar_list){0}) == 1.0);
    CHECK_NEAR(ar_sum_f(LF(0.5, 0.25, 0.25)), 1.0);
    CHECK(ar_sum_f((ar_list){0}) == 0.0);
    { /* Kahan: summing 0.1 ten million times is far closer than naive */
      ar_list ten = {0};
      for (int i = 0; i < 1000000; i++) { double v = 0.1; ar_list_push(&ten, &v, 8, NULL); }
      double ks = ar_sum_f(ten), naive = 0;
      for (int i = 0; i < 1000000; i++) naive += 0.1;
      CHECK(fabs(ks - 100000.0) < fabs(naive - 100000.0) && fabs(ks - 100000.0) < 1e-9); }
    { ar_list bl = {0}; bool v[] = {true, false, true, true};
      for (int i = 0; i < 4; i++) ar_list_push(&bl, &v[i], 1, NULL);
      CHECK(ar_sum_b(bl) == 3); }

    ar_list odd = LI(5, 1, 3), even = LI(4, 1, 3, 2);
    CHECK_NEAR(ar_stat(odd, AR_INT, AR_MEAN, 0, 0), 3.0);
    CHECK_NEAR(ar_stat(odd, AR_INT, AR_MEDIAN, 0, 0), 3.0);
    CHECK_NEAR(ar_stat(even, AR_INT, AR_MEDIAN, 0, 0), 2.5);
    CHECK_NEAR(ar_stat(LI(7), AR_INT, AR_MEDIAN, 0, 0), 7.0);
    ar_list vv = LI(2, 4, 4, 4, 5, 5, 7, 9);
    CHECK_NEAR(ar_stat(vv, AR_INT, AR_MEAN, 0, 0), 5.0);
    CHECK_NEAR(ar_stat(vv, AR_INT, AR_VARIANCE, 0, 0), 4.0);
    CHECK_NEAR(ar_stat(vv, AR_INT, AR_STDDEV, 0, 0), 2.0);
    CHECK_NEAR(ar_stat(LI(5), AR_INT, AR_VARIANCE, 0, 0), 0.0);
    ar_list ff = LF(1.0, 2.0, 3.0, 4.0);
    CHECK_NEAR(ar_stat(ff, AR_FLOAT, AR_MEAN, 0, 0), 2.5);
    CHECK_NEAR(ar_stat(ff, AR_FLOAT, AR_VARIANCE, 0, 0), 1.25);
    CHECK_NEAR(ar_stat(ff, AR_FLOAT, AR_MEDIAN, 0, 0), 2.5);
    CHECK_NEAR(ar_stat(ff, AR_FLOAT, AR_PERCENTILE, 0, 0), 1.0);
    CHECK_NEAR(ar_stat(ff, AR_FLOAT, AR_PERCENTILE, 100, 0), 4.0);
    CHECK_NEAR(ar_stat(ff, AR_FLOAT, AR_PERCENTILE, 50, 0), 2.5);
    CHECK_NEAR(ar_stat(ff, AR_FLOAT, AR_PERCENTILE, 25, 0), 1.75);
    CHECK_NEAR(ar_stat(LI(10, 20), AR_INT, AR_PERCENTILE, 90, 0), 19.0);
    CHECK_NEAR(ar_stat(LI(10), AR_INT, AR_PERCENTILE, 100, 0), 10.0);
    CHECK_NEAR(ar_stat(LI(9, 1, 5), AR_INT, AR_PERCENTILE, 100, 0), 9.0); /* unsorted input */
    CHECK(isnan(ar_stat((ar_list){0}, AR_INT, AR_MEAN, 0, 0)));
    CHECK(isnan(ar_stat((ar_list){0}, AR_INT, AR_MEDIAN, 0, 0)));
    CHECK(isnan(ar_stat((ar_list){0}, AR_FLOAT, AR_STDDEV, 0, 0)));
    CHECK(isnan(ar_stat((ar_list){0}, AR_INT, AR_PERCENTILE, 50, 0)));
    CHECK_NEAR(ar_stat(LF(1e9 + 1, 1e9 + 2, 1e9 + 3), AR_FLOAT, AR_VARIANCE, 0, 0), 2.0 / 3.0); /* Welford stays accurate */

    ar_list s = LI(1, 2, 3, 2, 1, 2, 3, 2, 1, 2, 100);
    ar_list sus = ar_sus(s, AR_INT);
    CHECK_LI(sus, 100);
    CHECK(ar_sus(LI(5, 5, 5), AR_INT).len == 0);
    CHECK(ar_sus((ar_list){0}, AR_INT).len == 0);
    ar_list susf = ar_sus(LF(1.0, 1.1, 0.9, 1.0, 1.05, 0.95, 1.0, 1.0, -50.0), AR_FLOAT);
    CHECK(susf.len == 1 && AR_LDATA(susf, double)[0] == -50.0);

    /* CSV */
    ar_list r = ar_parse_csv(S("a,b,c\n1,2,3\n"));
    CHECK(r.len == 2);
    CHECK_LS(AR_LDATA(r, ar_list)[0], "a", "b", "c");
    CHECK_LS(AR_LDATA(r, ar_list)[1], "1", "2", "3");
    r = ar_parse_csv(S("a,b\r\n1,2\r\n"));
    CHECK(r.len == 2);
    CHECK_LS(AR_LDATA(r, ar_list)[0], "a", "b");
    CHECK_LS(AR_LDATA(r, ar_list)[1], "1", "2");
    r = ar_parse_csv(S("a,b\n1,2"));
    CHECK(r.len == 2);
    CHECK_LS(AR_LDATA(r, ar_list)[1], "1", "2");
    r = ar_parse_csv(S("\"x,y\",\"say \"\"hi\"\"\",\"line1\nline2\"\n"));
    CHECK(r.len == 1);
    CHECK_LS(AR_LDATA(r, ar_list)[0], "x,y", "say \"hi\"", "line1\nline2");
    r = ar_parse_csv(S("\"a\r\nb\",c\r\n"));
    CHECK(r.len == 1);
    CHECK_LS(AR_LDATA(r, ar_list)[0], "a\r\nb", "c");
    r = ar_parse_csv(S(",,\na,,\n,b,"));
    CHECK(r.len == 3);
    CHECK_LS(AR_LDATA(r, ar_list)[0], "", "", "");
    CHECK_LS(AR_LDATA(r, ar_list)[1], "a", "", "");
    CHECK_LS(AR_LDATA(r, ar_list)[2], "", "b", "");
    r = ar_parse_csv(S("a\n\nb\n"));
    CHECK(r.len == 2); /* blank lines are skipped */
    r = ar_parse_csv(S("\"\",x\n"));
    CHECK(r.len == 1);
    CHECK_LS(AR_LDATA(r, ar_list)[0], "", "x");
    r = ar_parse_csv(S("\"\"\n"));
    CHECK(r.len == 1);
    CHECK_LS(AR_LDATA(r, ar_list)[0], "");
    CHECK(ar_parse_csv(S("")).len == 0);
    CHECK(ar_parse_csv(S("\n\n")).len == 0);
    r = ar_parse_csv(S("\"unterminated,x\ny"));
    CHECK(r.len == 1);
    CHECK_LS(AR_LDATA(r, ar_list)[0], "unterminated,x\ny");
    r = ar_parse_csv(S("a,b\rc,d\r"));
    CHECK(r.len == 2); /* bare CR as a line break */
    r = ar_parse_csv(S("héllo,wörld\n"));
    CHECK_LS(AR_LDATA(r, ar_list)[0], "héllo", "wörld");

    /* to_csv */
    ar_list rows = {0}, row1 = LS("name", "note"), row2 = LS("a,b", "say \"x\""), row3 = LS("multi\nline", ""), row4 = LS("cr\rhere", "plain");
    ar_list_push(&rows, &row1, sizeof(ar_list), NULL);
    ar_list_push(&rows, &row2, sizeof(ar_list), NULL);
    ar_list_push(&rows, &row3, sizeof(ar_list), NULL);
    ar_list_push(&rows, &row4, sizeof(ar_list), NULL);
    ar_str csv = ar_to_csv(rows);
    CHECK_STR(csv, "name,note\n\"a,b\",\"say \"\"x\"\"\"\n\"multi\nline\",\n\"cr\rhere\",plain\n");
    ar_list back = ar_parse_csv(csv);
    CHECK(back.len == 4);
    for (int i = 0; i < 4; i++) {
        ar_list x = AR_LDATA(rows, ar_list)[i], y = AR_LDATA(back, ar_list)[i];
        bool same = x.len == y.len;
        for (int64_t c = 0; c < x.len && same; c++) same = ar_str_eq(AR_LDATA(x, ar_str)[c], AR_LDATA(y, ar_str)[c]);
        CHECK(same);
    }
    CHECK_STR(ar_to_csv((ar_list){0}), "");
    { ar_list er = {0}, em = {0}, e1 = LS(""), e3 = LS("", "");
      ar_list_push(&er, &em, sizeof(ar_list), NULL);
      ar_list_push(&er, &e1, sizeof(ar_list), NULL);
      ar_list_push(&er, &e3, sizeof(ar_list), NULL);
      ar_str o = ar_to_csv(er);
      CHECK_STR(o, "\n\"\"\n,\n");
      ar_list rb = ar_parse_csv(o);
      CHECK(rb.len == 2 && AR_LDATA(rb, ar_list)[0].len == 1 && AR_LDATA(rb, ar_list)[1].len == 2); /* lone empty field survives, empty row is dropped */ }
    { ar_list one = {0}, ro = LS("", "x");
      ar_list_push(&one, &ro, sizeof(ar_list), NULL);
      ar_list rb = ar_parse_csv(ar_to_csv(one));
      CHECK(rb.len == 1 && ls_eq(AR_LDATA(rb, ar_list)[0], 2, (const char *[]){"", "x"})); }
    /* round trip of a big random-ish table */
    { ar_list big = {0};
      for (int i = 0; i < 300; i++) {
          char a[40], b[40];
          snprintf(a, sizeof a, "v%d,%d", i, i * 7);
          snprintf(b, sizeof b, "\"q%d\"\n", i);
          ar_list rw = {0};
          ar_push_str(&rw, ar_copy_buf(a, (int64_t)strlen(a)));
          ar_push_str(&rw, ar_copy_buf(b, (int64_t)strlen(b)));
          ar_push_str(&rw, S(""));
          ar_list_push(&big, &rw, sizeof(ar_list), NULL);
      }
      ar_list rb = ar_parse_csv(ar_to_csv(big));
      bool same = rb.len == 300;
      for (int64_t i = 0; i < 300 && same; i++) {
          ar_list x = AR_LDATA(big, ar_list)[i], y = AR_LDATA(rb, ar_list)[i];
          same = x.len == y.len;
          for (int64_t c = 0; c < x.len && same; c++) same = ar_str_eq(AR_LDATA(x, ar_str)[c], AR_LDATA(y, ar_str)[c]);
      }
      CHECK(same); }

    /* table & bars: must simply not crash */
    {
        FILE *keep = stdout;
        fflush(stdout);
        FILE *nul = freopen("/dev/null", "w", stdout);
        ar_list t = {0}, h = LS("name", "qty", "é"), r1 = LS("apple", "3", "x"), r2 = LS("kiwi", "12.5"), r3 = LS("日本", "", "");
        ar_list_push(&t, &h, sizeof(ar_list), NULL);
        ar_list_push(&t, &r1, sizeof(ar_list), NULL);
        ar_list_push(&t, &r2, sizeof(ar_list), NULL);
        ar_list_push(&t, &r3, sizeof(ar_list), NULL);
        ar_table(t);
        ar_table((ar_list){0});
        ar_list only = {0};
        ar_list_push(&only, &h, sizeof(ar_list), NULL);
        ar_table(only);
        ar_list empties = {0}, em = {0};
        ar_list_push(&empties, &em, sizeof(ar_list), NULL);
        ar_table(empties);
        ar_bars(LS("a", "bb", "long label"), LI(1, 5, 0), AR_INT);
        ar_bars(LS("a", "b"), LF(1.5, 3.0), AR_FLOAT);
        ar_bars((ar_list){0}, (ar_list){0}, AR_INT);
        ar_bars(LS("neg"), LI(-3), AR_INT);
        ar_bars(LS("a", "b"), LI(1), AR_INT);
        ar_print(S("x"), true);
        ar_print((ar_str){0}, false);
        fflush(stdout);
        (void)nul;
        (void)keep;
    }
}

/* ---- io ---- */
static void test_io(void) {
    const char *path = "/tmp/aryan_runtime_test_io.txt";
    ar_str ps = ST(path);
    res_void w = ar_write_file(ps, S("line1\r\nline2\n"), false);
    CHECK(w.ok);
    w = ar_write_file(ps, S("line3"), true);
    CHECK(w.ok);
    res_str rd = ar_read_file(ps);
    CHECK(rd.ok && ar_str_eq(rd.val, S("line1\r\nline2\nline3")));
    res_list_str rl = ar_read_lines(ps);
    CHECK(rl.ok && ls_eq(rl.val, 3, (const char *[]){"line1", "line2", "line3"}));
    CHECK(ar_file_exists(ps));
    w = ar_write_file(ps, S(""), false);
    rd = ar_read_file(ps);
    CHECK(w.ok && rd.ok && rd.val.len == 0);
    w = ar_write_file(ps, (ar_str){0}, false);
    CHECK(w.ok);
    ar_write_file(ps, S("a,b\n1,2\n"), false);
    res_list_list_str rc = ar_read_csv(ps);
    CHECK(rc.ok && rc.val.len == 2);
    { ar_str big = ar_repeat(S("0123456789"), 20000); /* > 64 KiB read buffer */
      ar_write_file(ps, big, false);
      rd = ar_read_file(ps);
      CHECK(rd.ok && ar_str_eq(rd.val, big)); }
    remove(path);
    CHECK(!ar_file_exists(ps));
    rd = ar_read_file(ps);
    CHECK(!rd.ok && rd.err.len > 0 && ar_contains_str(rd.err, S("can't open")));
    CHECK(!ar_read_lines(ps).ok && !ar_read_csv(ps).ok);
    w = ar_write_file(S("/nonexistent_dir_xyz/f.txt"), S("x"), false);
    CHECK(!w.ok && w.err.len > 0);
    CHECK(!ar_file_exists(S("/nonexistent_dir_xyz/f.txt")));

    ar_argc = 3;
    char *av[] = {"prog", "one", "two"};
    ar_argv = av;
    CHECK_LS(ar_args(), "one", "two");
    ar_argc = 1;
    CHECK(ar_args().len == 0);
    setenv("ARYAN_TEST_VAR", "hello", 1);
    opt_str e = ar_env(S("ARYAN_TEST_VAR"));
    CHECK(e.has && ar_str_eq(e.val, S("hello")));
    CHECK(!ar_env(S("ARYAN_TEST_VAR_UNSET_XYZ")).has);

    /* stdin: feed a file through freopen */
    FILE *f = fopen("/tmp/aryan_runtime_test_in.txt", "wb");
    fputs("first\r\nsecond\n\nlast", f);
    fclose(f);
    FILE *in = freopen("/tmp/aryan_runtime_test_in.txt", "rb", stdin);
    if (in) {
        opt_str i1 = ar_input(), i2 = ar_input(), i3 = ar_input(), i4 = ar_input(), i5 = ar_input();
        CHECK(i1.has && ar_str_eq(i1.val, S("first")));
        CHECK(i2.has && ar_str_eq(i2.val, S("second")));
        CHECK(i3.has && i3.val.len == 0);
        CHECK(i4.has && ar_str_eq(i4.val, S("last")));
        CHECK(!i5.has);
    }
    remove("/tmp/aryan_runtime_test_in.txt");
}

/* ---- jokes ---- */
static void test_jokes(void) {
    CHECK_STR(ar_tatted(S("Aryan")), "𝔄𝔯𝔶𝔞𝔫");
    CHECK_STR(ar_tatted(S("")), "");
    CHECK_STR(ar_tatted(S("abc XYZ 123!")), "𝔞𝔟𝔠 𝔛𝔜ℨ 123!");
    CHECK_STR(ar_tatted(S("CHIRZ")), "ℭℌℑℜℨ");
    CHECK_STR(ar_tatted(S("chirz")), "𝔠𝔥𝔦𝔯𝔷");
    CHECK_STR(ar_tatted(S("ABDEFGJKLMNOPQSTUVWXY")), "𝔄𝔅𝔇𝔈𝔉𝔊𝔍𝔎𝔏𝔐𝔑𝔒𝔓𝔔𝔖𝔗𝔘𝔙𝔚𝔛𝔜");
    CHECK_STR(ar_tatted(S("é😀€x")), "é😀€𝔵"); /* non-ASCII passes through */
    CHECK_STR(ar_tatted(AR_STR("a\xE2\x82", 3)), "𝔞\xE2\x82"); /* truncated sequence stays in bounds */
    { ar_str all = ar_tatted(S("abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ")); CHECK(ar_str_len(all) == 52); }

    int64_t a1 = ar_aura(S("Aryan")), a2 = ar_aura(S("Aryan")), a3 = ar_aura(S("Aryan!"));
    CHECK(a1 == a2 && a1 != a3);
    bool inr = true;
    for (int i = 0; i < 5000; i++) {
        char buf[16];
        int n = snprintf(buf, sizeof buf, "s%d", i);
        int64_t v = ar_aura(AR_STR(buf, n));
        if (v < -9999 || v > 9999) inr = false;
    }
    CHECK(inr);
    int64_t e = ar_aura(S(""));
    CHECK(e >= -9999 && e <= 9999 && e == ar_aura((ar_str){0}));

    CHECK_STR(ar_rizz(S("hello world")), "Hello World \xf0\x9f\x98\x8f");
    CHECK_STR(ar_rizz(S("")), " \xf0\x9f\x98\x8f");
    CHECK_STR(ar_rizz(S("  a  b")), "  A  B \xf0\x9f\x98\x8f");
    CHECK_STR(ar_rizz(S("ALREADY big")), "ALREADY Big \xf0\x9f\x98\x8f");
    CHECK_STR(ar_rizz(S("1abc")), "1abc \xf0\x9f\x98\x8f");

    ar_seed(1);
    ar_str npc = ar_npc();
    CHECK(npc.len > 10);
    ar_str yap = ar_yap(5);
    CHECK(ar_words(yap).len == 5);
    CHECK(ar_yap(0).len == 0);
    CHECK(ar_words(ar_yap(1000)).len == 1000);

    FILE *keep_err = stderr;
    (void)keep_err;
    fflush(stdout);
    FILE *nul = freopen("/dev/null", "w", stdout);
    FILE *nule = freopen("/dev/null", "w", stderr);
    for (int i = 0; i < 20; i++) ar_tatted_flash();
    ar_bruh(S("whatever"), 3);
    ar_no_cap(true, S("fine"), 1);
    ar_eprint(S("hi"));
    (void)nul; (void)nule;
}

int main(void) {
    t_out = fdopen(dup(2), "w");
    setvbuf(t_out, NULL, _IONBF, 0);
    test_core();
    test_lists();
    test_retain_hooks();
    test_sorting();
    test_maps();
    test_text();
    test_data();
    test_io();
    test_jokes();
    fprintf(t_out, "%d passed, %d failed\n", t_pass, t_fail);
    return t_fail ? 1 : 0;
}
