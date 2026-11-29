/* ==== Aryan runtime: maps ====
 * Hash maps with int or str keys. They remember insertion order (like Python dicts)
 * and are copy-on-write values, just like lists. */

typedef struct { int kind; size_t vsz; ar_retain_fn vr; } ar_mapdesc;
typedef struct {
    int64_t rc, len, n, cap, hcap; /* len = live entries, n = used entry slots */
    int64_t *idx;                  /* hash index: 0 = empty, else entry + 1 */
    char *keys, *vals;
    bool *alive;
} ar_mbuf;
typedef struct { ar_mbuf *b; } ar_map;

static inline size_t ar_ksz(int kind) { return kind == AR_STR ? sizeof(ar_str) : sizeof(int64_t); }

static uint64_t ar_hash(const void *k, int kind) {
    if (kind == AR_STR) {
        ar_str s = *(const ar_str *)k;
        uint64_t h = 1469598103934665603ULL;
        for (int64_t i = 0; i < s.len; i++) { h ^= (unsigned char)s.ptr[i]; h *= 1099511628211ULL; }
        return h ^ (h >> 29);
    }
    uint64_t z = (uint64_t)*(const int64_t *)k + 0x9e3779b97f4a7c15ULL;
    z = (z ^ (z >> 30)) * 0xbf58476d1ce4e5b9ULL;
    z = (z ^ (z >> 27)) * 0x94d049bb133111ebULL;
    return z ^ (z >> 31);
}
static inline bool ar_keq(const void *a, const void *b, int kind) {
    if (kind == AR_STR) return ar_str_eq(*(const ar_str *)a, *(const ar_str *)b);
    return *(const int64_t *)a == *(const int64_t *)b;
}

static inline ar_map ar_map_retain(ar_map m) {
    if (m.b) m.b->rc++;
    return m;
}
static inline int64_t ar_map_len(ar_map m) { return m.b ? m.b->len : 0; }

static ar_mbuf *ar_mbuf_new(int kind, size_t vsz, int64_t cap) {
    ar_mbuf *b = ar_xmalloc(sizeof(ar_mbuf));
    memset(b, 0, sizeof *b);
    b->rc = 1;
    b->cap = cap;
    b->hcap = 16;
    while (b->hcap < cap * 2) b->hcap *= 2;
    b->idx = calloc(ar_size((size_t)b->hcap, 1, 0), sizeof(int64_t));
    b->keys = ar_xmalloc(ar_size((size_t)cap, ar_ksz(kind), 0));
    b->vals = ar_xmalloc(ar_size((size_t)cap, vsz ? vsz : 1, 0));
    b->alive = ar_xmalloc((size_t)cap);
    if (!b->idx) ar_oom();
    return b;
}
static void ar_mbuf_index(ar_mbuf *b, int64_t e, int kind) {
    int64_t mask = b->hcap - 1, s = (int64_t)(ar_hash(b->keys + e * ar_ksz(kind), kind) & (uint64_t)mask);
    while (b->idx[s]) s = (s + 1) & mask;
    b->idx[s] = e + 1;
}
/* copy the live entries of `src` (in order) into a fresh buffer */
static ar_mbuf *ar_mbuf_copy(const ar_mbuf *src, const ar_mapdesc *d, int64_t cap, bool retain_vals) {
    size_t ks = ar_ksz(d->kind);
    ar_mbuf *b = ar_mbuf_new(d->kind, d->vsz, cap);
    if (src) {
        for (int64_t e = 0; e < src->n; e++) {
            if (!src->alive[e]) continue;
            memcpy(b->keys + b->n * ks, src->keys + e * ks, ks);
            memcpy(b->vals + b->n * d->vsz, src->vals + e * d->vsz, d->vsz);
            if (retain_vals && d->vr) d->vr(b->vals + b->n * d->vsz);
            b->alive[b->n] = true;
            ar_mbuf_index(b, b->n, d->kind);
            b->n++;
        }
        b->len = b->n;
    }
    return b;
}
static int64_t ar_map_find(const ar_mbuf *b, const void *key, int kind) {
    if (!b) return -1;
    size_t ks = ar_ksz(kind);
    int64_t mask = b->hcap - 1, s = (int64_t)(ar_hash(key, kind) & (uint64_t)mask);
    while (b->idx[s]) {
        int64_t e = b->idx[s] - 1;
        if (b->alive[e] && ar_keq(b->keys + e * ks, key, kind)) return e;
        s = (s + 1) & mask;
    }
    return -1;
}
static void ar_map_unique(ar_map *m, const ar_mapdesc *d) {
    if (!m->b) { m->b = ar_mbuf_new(d->kind, d->vsz, 8); return; }
    if (m->b->rc == 1) return;
    ar_mbuf *old = m->b;
    m->b = ar_mbuf_copy(old, d, old->len * 2 > 8 ? old->len * 2 : 8, true);
    old->rc--;
}
static void *ar_map_get(ar_map m, const void *key, const ar_mapdesc *d) {
    int64_t e = ar_map_find(m.b, key, d->kind);
    return e < 0 ? NULL : m.b->vals + e * d->vsz;
}
static void *ar_map_slot(ar_map *m, const void *key, const ar_mapdesc *d) {
    ar_map_unique(m, d);
    int64_t e = ar_map_find(m->b, key, d->kind);
    if (e >= 0) return m->b->vals + e * d->vsz;
    if (m->b->n == m->b->cap) { /* grow (and drop removed entries) */
        ar_mbuf *old = m->b;
        m->b = ar_mbuf_copy(old, d, old->len * 2 > 8 ? old->len * 2 : 8, false);
        free(old->idx); free(old->keys); free(old->vals); free(old->alive); free(old);
    }
    ar_mbuf *b = m->b;
    size_t ks = ar_ksz(d->kind);
    e = b->n++;
    memcpy(b->keys + e * ks, key, ks);
    memset(b->vals + e * d->vsz, 0, d->vsz);
    b->alive[e] = true;
    b->len++;
    ar_mbuf_index(b, e, d->kind);
    return b->vals + e * d->vsz;
}
static bool ar_map_remove(ar_map *m, const void *key, const ar_mapdesc *d) {
    if (ar_map_find(m->b, key, d->kind) < 0) return false;
    ar_map_unique(m, d);
    int64_t e = ar_map_find(m->b, key, d->kind);
    m->b->alive[e] = false;
    m->b->len--;
    return true;
}
static ar_list ar_map_keys(ar_map m, const ar_mapdesc *d) {
    size_t ks = ar_ksz(d->kind);
    ar_list out = ar_list_alloc(ar_map_len(m), ks);
    if (m.b)
        for (int64_t e = 0; e < m.b->n; e++)
            if (m.b->alive[e]) memcpy(AR_LPTR(out, out.len++, ks), m.b->keys + e * ks, ks);
    return out;
}
static ar_list ar_map_values(ar_map m, const ar_mapdesc *d) {
    ar_list out = ar_list_alloc(ar_map_len(m), d->vsz);
    if (m.b)
        for (int64_t e = 0; e < m.b->n; e++)
            if (m.b->alive[e]) memcpy(AR_LPTR(out, out.len++, d->vsz), m.b->vals + e * d->vsz, d->vsz);
    ar_retain_each(out, d->vsz, d->vr);
    return out;
}

/* unique() for scalar lists, keeping first occurrences in order */
static ar_list ar_unique(ar_list l, int kind) {
    size_t es = ar_kind_size(kind);
    ar_list out = ar_list_alloc(l.len, es);
    if (kind == AR_INT || kind == AR_STR) {
        ar_mapdesc d = {kind, 1, NULL};
        ar_map seen = {0};
        for (int64_t i = 0; i < l.len; i++) {
            void *k = AR_LPTR(l, i, es);
            if (ar_map_find(seen.b, k, kind) >= 0) continue;
            ar_map_slot(&seen, k, &d);
            memcpy(AR_LPTR(out, out.len++, es), k, es);
        }
    } else {
        for (int64_t i = 0; i < l.len; i++) {
            void *k = AR_LPTR(l, i, es);
            if (ar_index_of(out, k, kind) < 0) memcpy(AR_LPTR(out, out.len++, es), k, es);
        }
    }
    return out;
}
