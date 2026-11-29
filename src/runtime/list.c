/* ==== Aryan runtime: lists ====
 * A list is {buffer, length}. Buffers are reference counted and copy-on-write:
 * copying a list just bumps the count, and the first mutation of a shared buffer
 * makes a private copy. So lists behave like plain values (no aliasing surprises)
 * but are cheap to pass around, and mutation is in-place when nobody else looks. */

typedef struct { int64_t rc; int64_t cap; int64_t pad_[2]; } ar_lbuf;
typedef struct { ar_lbuf *b; int64_t len; } ar_list;
typedef void (*ar_retain_fn)(void *);

#define AR_LDATA(l, T) ((T *)(void *)((l).b + 1))
#define AR_LPTR(l, i, esz) ((char *)(void *)((l).b + 1) + (size_t)(i) * (esz))

typedef struct { bool ok; ar_list val; ar_str err; } res_list_str;
typedef struct { bool ok; ar_list val; ar_str err; } res_list_list_str;

static ar_list ar_list_alloc(int64_t cap, size_t esz) {
    if (cap < 1) cap = 1;
    ar_lbuf *b = ar_xmalloc(ar_size((size_t)cap, esz, sizeof(ar_lbuf)));
    b->rc = 1;
    b->cap = cap;
    return (ar_list){b, 0};
}

static inline ar_list ar_list_retain(ar_list l) {
    if (l.b) l.b->rc++;
    return l;
}

static void ar_retain_each(ar_list l, size_t esz, ar_retain_fn er) {
    if (er) for (int64_t i = 0; i < l.len; i++) er(AR_LPTR(l, i, esz));
}

/* make `l` the only owner of a buffer with room for `need` elements */
static void ar_list_unique(ar_list *l, int64_t need, size_t esz, ar_retain_fn er) {
    if (l->b && l->b->rc == 1) {
        if (l->b->cap >= need) return;
        int64_t nc = l->b->cap * 2;
        if (nc < need) nc = need;
        l->b = ar_xrealloc(l->b, ar_size((size_t)nc, esz, sizeof(ar_lbuf)));
        l->b->cap = nc;
        return;
    }
    int64_t nc = need > l->len ? (need * 2 > 8 ? need * 2 : 8) : need;
    ar_list n = ar_list_alloc(nc, esz);
    if (l->len) {
        memcpy(n.b + 1, l->b + 1, (size_t)l->len * esz);
        n.len = l->len;
        ar_retain_each(n, esz, er);
    }
    if (l->b) l->b->rc--;
    *l = n;
}

static void ar_list_push(ar_list *l, const void *v, size_t esz, ar_retain_fn er) {
    if (!(l->b && l->b->rc == 1 && l->b->cap > l->len)) ar_list_unique(l, l->len + 1, esz, er);
    memcpy(AR_LPTR(*l, l->len, esz), v, esz);
    l->len++;
}

static inline int64_t ar_idx(int64_t i, int64_t len, int line) {
    if (i < 0) i += len;
    if (AR_UNLIKELY(i < 0 || i >= len))
        ar_panic(line, "index %lld is out of bounds (length is %lld) - use get(xs, i) for a safe `?T`",
                 (long long)(i < 0 ? i - len : i), (long long)len);
    return i;
}
static inline void *ar_list_at(ar_list l, int64_t i, size_t esz, int line) {
    return AR_LPTR(l, ar_idx(i, l.len, line), esz);
}
static void *ar_list_mut(ar_list *l, int64_t i, size_t esz, ar_retain_fn er, int line) {
    i = ar_idx(i, l->len, line);
    ar_list_unique(l, l->len, esz, er);
    return AR_LPTR(*l, i, esz);
}
static bool ar_list_pop(ar_list *l, void *out, size_t esz, ar_retain_fn er) {
    if (l->len == 0) return false;
    memcpy(out, AR_LPTR(*l, l->len - 1, esz), esz);
    if (er) er(out);
    l->len--;
    return true;
}
static void ar_list_clear(ar_list *l) {
    if (l->b && l->b->rc > 1) { l->b->rc--; l->b = NULL; }
    l->len = 0;
}

static ar_list ar_list_copy_range(ar_list l, int64_t a, int64_t b, size_t esz, ar_retain_fn er) {
    if (b <= a) return (ar_list){0};
    ar_list n = ar_list_alloc(b - a, esz);
    memcpy(n.b + 1, AR_LPTR(l, a, esz), (size_t)(b - a) * esz);
    n.len = b - a;
    ar_retain_each(n, esz, er);
    return n;
}
static void ar_slice_bounds(int64_t len, bool ha, int64_t *a, bool hb, int64_t *b) {
    if (!ha) *a = 0;
    if (!hb) *b = len;
    if (*a < 0) *a += len;
    if (*b < 0) *b += len;
    if (*a < 0) *a = 0;
    if (*b > len) *b = len;
    if (*a > len) *a = len;
}
static ar_list ar_list_slice(ar_list l, bool ha, int64_t a, bool hb, int64_t b, size_t esz, ar_retain_fn er) {
    ar_slice_bounds(l.len, ha, &a, hb, &b);
    return ar_list_copy_range(l, a, b, esz, er);
}
static ar_list ar_list_concat(ar_list a, ar_list b, size_t esz, ar_retain_fn er) {
    if (b.len == 0) return ar_list_retain(a);
    if (a.len == 0) return ar_list_retain(b);
    ar_list n = ar_list_alloc(a.len + b.len, esz);
    memcpy(n.b + 1, a.b + 1, (size_t)a.len * esz);
    memcpy(AR_LPTR(n, a.len, esz), b.b + 1, (size_t)b.len * esz);
    n.len = a.len + b.len;
    ar_retain_each(n, esz, er);
    return n;
}
static ar_list ar_list_reversed(ar_list l, size_t esz, ar_retain_fn er) {
    ar_list n = ar_list_alloc(l.len, esz);
    for (int64_t i = 0; i < l.len; i++) memcpy(AR_LPTR(n, i, esz), AR_LPTR(l, l.len - 1 - i, esz), esz);
    n.len = l.len;
    ar_retain_each(n, esz, er);
    return n;
}
static ar_list ar_list_flatten(ar_list xss, size_t esz, ar_retain_fn er) {
    int64_t total = 0;
    for (int64_t i = 0; i < xss.len; i++) total += AR_LDATA(xss, ar_list)[i].len;
    ar_list n = ar_list_alloc(total, esz);
    for (int64_t i = 0; i < xss.len; i++) {
        ar_list x = AR_LDATA(xss, ar_list)[i];
        if (x.len) memcpy(AR_LPTR(n, n.len, esz), x.b + 1, (size_t)x.len * esz);
        n.len += x.len;
    }
    ar_retain_each(n, esz, er);
    return n;
}
static ar_list ar_list_chunk(ar_list l, int64_t size, size_t esz, ar_retain_fn er, int line) {
    if (size <= 0) ar_panic(line, "chunk size must be positive, got %lld", (long long)size);
    ar_list out = ar_list_alloc(l.len / size + (l.len % size != 0), sizeof(ar_list));
    for (int64_t i = 0; i < l.len;) {
        int64_t e = l.len - i > size ? i + size : l.len; /* no overflow for huge sizes */
        ar_list c = ar_list_copy_range(l, i, e, esz, er);
        AR_LDATA(out, ar_list)[out.len++] = c;
        i = e;
    }
    return out;
}
static ar_list ar_list_mask(ar_list l, ar_list mask, size_t esz, ar_retain_fn er, int line) {
    if (l.len != mask.len)
        ar_panic(line, "mask has length %lld but the list has %lld", (long long)mask.len, (long long)l.len);
    ar_list n = ar_list_alloc(l.len, esz);
    for (int64_t i = 0; i < l.len; i++)
        if (AR_LDATA(mask, bool)[i]) memcpy(AR_LPTR(n, n.len++, esz), AR_LPTR(l, i, esz), esz);
    ar_retain_each(n, esz, er);
    return n;
}
static ar_list ar_range(int64_t a, int64_t b, int64_t step, int line) {
    if (step == 0) ar_panic(line, "range step can't be 0");
    int64_t n = 0; /* computed in unsigned arithmetic so extreme bounds can't overflow */
    if (step > 0 && b > a) n = (int64_t)(((uint64_t)b - (uint64_t)a - 1) / (uint64_t)step + 1);
    else if (step < 0 && a > b) n = (int64_t)(((uint64_t)a - (uint64_t)b - 1) / (0 - (uint64_t)step) + 1);
    ar_list l = ar_list_alloc(n, sizeof(int64_t));
    for (int64_t i = 0; i < n; i++) AR_LDATA(l, int64_t)[i] = (int64_t)((uint64_t)a + (uint64_t)i * (uint64_t)step);
    l.len = n;
    return l;
}
/* a..=b as a list, without overflowing when b is the largest int */
static ar_list ar_range_incl(int64_t a, int64_t b, int line) {
    if (b < a) return (ar_list){0};
    uint64_t n = (uint64_t)b - (uint64_t)a + 1;
    if (n == 0 || n > (uint64_t)INT64_MAX) ar_panic(line, "that range has too many numbers to fit in a list");
    ar_list l = ar_list_alloc((int64_t)n, sizeof(int64_t));
    for (uint64_t i = 0; i < n; i++) AR_LDATA(l, int64_t)[i] = (int64_t)((uint64_t)a + i);
    l.len = (int64_t)n;
    return l;
}
static ar_list ar_linspace(double a, double b, int64_t n) {
    ar_list l = ar_list_alloc(n, sizeof(double));
    for (int64_t i = 0; i < n; i++) AR_LDATA(l, double)[i] = n == 1 ? a : a + (b - a) * (double)i / (double)(n - 1);
    l.len = n > 0 ? n : 0;
    return l;
}
static ar_list ar_list_shuffled(ar_list l, size_t esz, ar_retain_fn er) {
    ar_list n = ar_list_copy_range(l, 0, l.len, esz, er);
    char tmp[256];
    char *t = esz <= sizeof tmp ? tmp : ar_xmalloc(esz);
    for (int64_t i = n.len - 1; i > 0; i--) {
        int64_t j = (int64_t)(ar_rand_u64() % (uint64_t)(i + 1));
        memcpy(t, AR_LPTR(n, i, esz), esz);
        memcpy(AR_LPTR(n, i, esz), AR_LPTR(n, j, esz), esz);
        memcpy(AR_LPTR(n, j, esz), t, esz);
    }
    if (t != tmp) free(t);
    return n;
}
static void ar_same_len(int64_t a, int64_t b, int line) {
    if (a != b) ar_panic(line, "element-wise math needs equal lengths, got %lld and %lld", (long long)a, (long long)b);
}

/* ---- comparing & sorting scalars (kind = AR_INT / AR_FLOAT / AR_BOOL / AR_STR) ---- */
static size_t ar_kind_size(int kind) {
    return kind == AR_STR ? sizeof(ar_str) : kind == AR_BOOL ? sizeof(bool) : 8;
}
static int ar_cmp_kind(const void *a, const void *b, int kind) {
    switch (kind) {
        case AR_INT: { int64_t x = *(const int64_t *)a, y = *(const int64_t *)b; return (x > y) - (x < y); }
        case AR_FLOAT: { double x = *(const double *)a, y = *(const double *)b; return (x > y) - (x < y); }
        case AR_BOOL: { bool x = *(const bool *)a, y = *(const bool *)b; return (x > y) - (x < y); }
        default: return ar_str_cmp(*(const ar_str *)a, *(const ar_str *)b);
    }
}
static bool ar_eq_kind(const void *a, const void *b, int kind) {
    if (kind == AR_STR) return ar_str_eq(*(const ar_str *)a, *(const ar_str *)b);
    return ar_cmp_kind(a, b, kind) == 0;
}

static const char *ar_sk_data;
static int ar_sk_kind;
static bool ar_sk_desc;
static int ar_sk_cmp(int64_t i, int64_t j) {
    size_t ks = ar_kind_size(ar_sk_kind);
    int c = ar_cmp_kind(ar_sk_data + (size_t)i * ks, ar_sk_data + (size_t)j * ks, ar_sk_kind);
    return ar_sk_desc ? -c : c;
}
static void ar_msort(int64_t *a, int64_t *tmp, int64_t n) { /* stable merge sort of indices */
    if (n < 2) return;
    if (n <= 16) {
        for (int64_t i = 1; i < n; i++) {
            int64_t v = a[i], j = i - 1;
            while (j >= 0 && ar_sk_cmp(a[j], v) > 0) { a[j + 1] = a[j]; j--; }
            a[j + 1] = v;
        }
        return;
    }
    int64_t m = n / 2;
    ar_msort(a, tmp, m);
    ar_msort(a + m, tmp, n - m);
    if (ar_sk_cmp(a[m - 1], a[m]) <= 0) return;
    int64_t i = 0, j = m, k = 0;
    while (i < m && j < n) tmp[k++] = ar_sk_cmp(a[j], a[i]) < 0 ? a[j++] : a[i++];
    while (i < m) tmp[k++] = a[i++];
    while (j < n) tmp[k++] = a[j++];
    memcpy(a, tmp, (size_t)n * sizeof(int64_t));
}
/* returns `l` reordered by `keys` (a list of scalars of `kind`) */
static ar_list ar_sort_by(ar_list l, ar_list keys, int kind, bool desc, size_t esz, ar_retain_fn er) {
    int64_t n = l.len;
    if (n == 0) return (ar_list){0};
    int64_t *perm = ar_xmalloc((size_t)n * sizeof(int64_t) * 2);
    for (int64_t i = 0; i < n; i++) perm[i] = i;
    ar_sk_data = (const char *)(keys.b + 1);
    ar_sk_kind = kind;
    ar_sk_desc = desc;
    ar_msort(perm, perm + n, n);
    ar_list out = ar_list_alloc(n, esz);
    for (int64_t i = 0; i < n; i++) memcpy(AR_LPTR(out, i, esz), AR_LPTR(l, perm[i], esz), esz);
    out.len = n;
    free(perm);
    ar_retain_each(out, esz, er);
    return out;
}
/* typed merge sort for plain numbers: no comparator calls, so it's ~5x faster */
#define AR_DEFINE_NUM_SORT(NAME, T)                                                      \
    static void NAME(T *a, T *tmp, int64_t n) {                                           \
        if (n <= 24) {                                                                    \
            for (int64_t i = 1; i < n; i++) {                                             \
                T v = a[i];                                                               \
                int64_t j = i - 1;                                                        \
                while (j >= 0 && a[j] > v) { a[j + 1] = a[j]; j--; }                     \
                a[j + 1] = v;                                                             \
            }                                                                             \
            return;                                                                       \
        }                                                                                 \
        int64_t m = n / 2;                                                                \
        NAME(a, tmp, m);                                                                  \
        NAME(a + m, tmp, n - m);                                                          \
        if (!(a[m] < a[m - 1])) return;                                                   \
        int64_t i = 0, j = m, k = 0;                                                      \
        while (i < m && j < n) tmp[k++] = a[j] < a[i] ? a[j++] : a[i++];                  \
        while (i < m) tmp[k++] = a[i++];                                                  \
        while (j < n) tmp[k++] = a[j++];                                                  \
        memcpy(a, tmp, (size_t)n * sizeof(T));                                            \
    }
AR_DEFINE_NUM_SORT(ar_msort_i64, int64_t)
AR_DEFINE_NUM_SORT(ar_msort_f64, double)

static ar_list ar_sorted(ar_list l, int kind, bool desc) {
    if ((kind == AR_INT || kind == AR_FLOAT) && l.len > 0) {
        ar_list out = ar_list_copy_range(l, 0, l.len, 8, NULL);
        void *tmp = ar_xmalloc((size_t)l.len * 8);
        if (kind == AR_INT) ar_msort_i64(AR_LDATA(out, int64_t), tmp, out.len);
        else ar_msort_f64(AR_LDATA(out, double), tmp, out.len);
        free(tmp);
        if (desc) { /* reverse in place; equal numbers are indistinguishable */
            char t[8];
            for (int64_t i = 0, j = out.len - 1; i < j; i++, j--) {
                memcpy(t, AR_LPTR(out, i, 8), 8);
                memcpy(AR_LPTR(out, i, 8), AR_LPTR(out, j, 8), 8);
                memcpy(AR_LPTR(out, j, 8), t, 8);
            }
        }
        return out;
    }
    return ar_sort_by(l, l, kind, desc, ar_kind_size(kind), NULL);
}
static int64_t ar_index_of(ar_list l, const void *v, int kind) {
    size_t ks = ar_kind_size(kind);
    for (int64_t i = 0; i < l.len; i++)
        if (ar_eq_kind(AR_LPTR(l, i, ks), v, kind)) return i;
    return -1;
}
static int64_t ar_argext(ar_list l, int kind, bool want_max) {
    if (l.len == 0) return -1;
    size_t ks = ar_kind_size(kind);
    int64_t best = 0;
    for (int64_t i = 1; i < l.len; i++) {
        int c = ar_cmp_kind(AR_LPTR(l, i, ks), AR_LPTR(l, best, ks), kind);
        if (want_max ? c > 0 : c < 0) best = i;
    }
    return best;
}
