/* ==== Aryan runtime: text ==== */

static inline bool ar_isspace(char c) { return c == ' ' || c == '\t' || c == '\n' || c == '\r' || c == '\f' || c == '\v'; }

static ar_str ar_upper(ar_str s) {
    char *p = ar_alloc((size_t)s.len + 1);
    for (int64_t i = 0; i < s.len; i++) p[i] = (s.ptr[i] >= 'a' && s.ptr[i] <= 'z') ? s.ptr[i] - 32 : s.ptr[i];
    return AR_STR(p, s.len);
}
static ar_str ar_lower(ar_str s) {
    char *p = ar_alloc((size_t)s.len + 1);
    for (int64_t i = 0; i < s.len; i++) p[i] = (s.ptr[i] >= 'A' && s.ptr[i] <= 'Z') ? s.ptr[i] + 32 : s.ptr[i];
    return AR_STR(p, s.len);
}
static ar_str ar_trim(ar_str s) {
    int64_t a = 0, b = s.len;
    while (a < b && ar_isspace(s.ptr[a])) a++;
    while (b > a && ar_isspace(s.ptr[b - 1])) b--;
    return AR_STR(s.ptr + a, b - a);
}

static void ar_push_str(ar_list *l, ar_str s) { ar_list_push(l, &s, sizeof(ar_str), NULL); }

static ar_list ar_chars(ar_str s) {
    ar_list out = ar_list_alloc(s.len, sizeof(ar_str));
    for (int64_t i = 0; i < s.len;) {
        int n = ar_u8len((unsigned char)s.ptr[i]);
        if (i + n > s.len) n = (int)(s.len - i);
        AR_LDATA(out, ar_str)[out.len++] = AR_STR(s.ptr + i, n);
        i += n;
    }
    return out;
}
static int64_t ar_find_bytes(ar_str s, ar_str sub, int64_t from) {
    if (sub.len == 0) return from <= s.len ? from : -1;
    for (int64_t i = from; i + sub.len <= s.len; i++) {
        const char *p = memchr(s.ptr + i, sub.ptr[0], (size_t)(s.len - sub.len - i + 1));
        if (!p) return -1;
        i = p - s.ptr;
        if (memcmp(p, sub.ptr, (size_t)sub.len) == 0) return i;
    }
    return -1;
}
static ar_list ar_split(ar_str s, ar_str sep) {
    if (sep.len == 0) return ar_chars(s);
    ar_list out = {0};
    int64_t start = 0;
    for (;;) {
        int64_t at = ar_find_bytes(s, sep, start);
        if (at < 0) break;
        ar_push_str(&out, AR_STR(s.ptr + start, at - start));
        start = at + sep.len;
    }
    ar_push_str(&out, AR_STR(s.ptr + start, s.len - start));
    return out;
}
static ar_list ar_words(ar_str s) {
    ar_list out = {0};
    int64_t i = 0;
    while (i < s.len) {
        while (i < s.len && ar_isspace(s.ptr[i])) i++;
        int64_t a = i;
        while (i < s.len && !ar_isspace(s.ptr[i])) i++;
        if (i > a) ar_push_str(&out, AR_STR(s.ptr + a, i - a));
    }
    return out;
}
static ar_list ar_lines(ar_str s) {
    ar_list out = {0};
    int64_t a = 0;
    for (int64_t i = 0; i <= s.len; i++) {
        if (i == s.len || s.ptr[i] == '\n') {
            if (i == s.len && a == s.len) break; /* no empty line after a trailing newline */
            int64_t b = i;
            if (b > a && s.ptr[b - 1] == '\r') b--;
            ar_push_str(&out, AR_STR(s.ptr + a, b - a));
            a = i + 1;
        }
    }
    return out;
}
static ar_str ar_join(ar_list xs, ar_str sep) {
    ar_sb b = {0};
    for (int64_t i = 0; i < xs.len; i++) {
        if (i) ar_sb_add(&b, sep);
        ar_sb_add(&b, AR_LDATA(xs, ar_str)[i]);
    }
    return ar_sb_done(&b);
}
static bool ar_contains_str(ar_str s, ar_str sub) { return ar_find_bytes(s, sub, 0) >= 0; }
static bool ar_starts_with(ar_str s, ar_str p) {
    return p.len <= s.len && (p.len == 0 || memcmp(s.ptr, p.ptr, (size_t)p.len) == 0);
}
static bool ar_ends_with(ar_str s, ar_str p) {
    return p.len <= s.len && (p.len == 0 || memcmp(s.ptr + s.len - p.len, p.ptr, (size_t)p.len) == 0);
}
static ar_str ar_replace(ar_str s, ar_str from, ar_str to) {
    if (from.len == 0) return s;
    ar_sb b = {0};
    int64_t start = 0;
    for (;;) {
        int64_t at = ar_find_bytes(s, from, start);
        if (at < 0) break;
        ar_sb_add(&b, AR_STR(s.ptr + start, at - start));
        ar_sb_add(&b, to);
        start = at + from.len;
    }
    ar_sb_add(&b, AR_STR(s.ptr + start, s.len - start));
    return ar_sb_done(&b);
}
static opt_int ar_find_str(ar_str s, ar_str sub) {
    int64_t at = ar_find_bytes(s, sub, 0);
    if (at < 0) return (opt_int){0};
    return (opt_int){true, ar_str_len(AR_STR(s.ptr, at))};
}
static ar_str ar_repeat(ar_str s, int64_t n) {
    ar_sb b = {0};
    for (int64_t i = 0; i < n; i++) ar_sb_add(&b, s);
    return ar_sb_done(&b);
}
static ar_str ar_str_reverse(ar_str s) {
    char *p = ar_alloc((size_t)s.len + 1);
    int64_t w = s.len;
    for (int64_t i = 0; i < s.len;) {
        int n = ar_u8len((unsigned char)s.ptr[i]);
        if (i + n > s.len) n = (int)(s.len - i);
        w -= n;
        memcpy(p + w, s.ptr + i, (size_t)n);
        i += n;
    }
    return AR_STR(p, s.len);
}
static ar_str ar_str_at(ar_str s, int64_t i, int line) {
    int64_t n = ar_str_len(s);
    i = ar_idx(i, n, line);
    int64_t a = ar_char_off(s, i), b = ar_char_off(s, i + 1);
    return AR_STR(s.ptr + a, b - a);
}
static ar_str ar_str_slice(ar_str s, bool ha, int64_t a, bool hb, int64_t b) {
    ar_slice_bounds(ar_str_len(s), ha, &a, hb, &b);
    if (b <= a) return AR_LIT("");
    int64_t x = ar_char_off(s, a), y = ar_char_off(s, b);
    return AR_STR(s.ptr + x, y - x);
}
static ar_str ar_pad(ar_str s, int64_t width, ar_str fill, bool left) {
    int64_t n = ar_str_len(s);
    if (n >= width || fill.len == 0) return s;
    ar_sb b = {0};
    if (!left) ar_sb_add(&b, s);
    for (int64_t i = n; i < width; i++) ar_sb_add(&b, fill);
    if (left) ar_sb_add(&b, s);
    return ar_sb_done(&b);
}
static int64_t ar_ord(ar_str s, int line) {
    if (s.len == 0) ar_panic(line, "ord() of an empty string");
    return (int64_t)ar_u8get(s, 0);
}
static ar_str ar_chr(int64_t cp) {
    ar_sb b = {0};
    ar_u8put(&b, (uint32_t)(cp < 0 || cp > 0x10FFFF || (cp >= 0xD800 && cp <= 0xDFFF) ? 0xFFFD : cp));
    return ar_sb_done(&b);
}
static ar_str ar_fixed(double x, int64_t digits) {
    char buf[512]; /* 1e308 with 30 decimals is ~340 chars */
    if (digits < 0) digits = 0;
    if (digits > 30) digits = 30;
    int n = snprintf(buf, sizeof buf, "%.*f", (int)digits, x);
    if (n < 0) n = 0;
    if ((size_t)n >= sizeof buf) n = (int)sizeof buf - 1;
    return ar_copy_buf(buf, n);
}

static res_int ar_parse_int(ar_str s0) {
    ar_str s = ar_trim(s0);
    int64_t i = 0;
    bool neg = false;
    if (i < s.len && (s.ptr[i] == '-' || s.ptr[i] == '+')) { neg = s.ptr[i] == '-'; i++; }
    if (i >= s.len) goto bad;
    uint64_t v = 0, limit = (uint64_t)INT64_MAX + (neg ? 1 : 0);
    bool digits = false;
    for (; i < s.len; i++) {
        char c = s.ptr[i];
        if (c == '_') continue;
        if (c < '0' || c > '9') goto bad;
        uint64_t d = (uint64_t)(c - '0');
        if (v > (limit - d) / 10) goto bad; /* v*10+d would exceed the limit (checked before it can wrap) */
        v = v * 10 + d;
        digits = true;
    }
    if (!digits) goto bad;
    return (res_int){.ok = true, .val = neg ? (int64_t)(0 - v) : (int64_t)v};
bad:
    return (res_int){.ok = false, .err = ar_concat(ar_concat(AR_LIT("`"), s0), AR_LIT("` isn't a whole number"))};
}
static res_float ar_parse_float(ar_str s0) {
    ar_str s = ar_trim(s0);
    if (s.len == 0 || s.len > 300) goto bad;
    char buf[320];
    for (int64_t i = 0; i < s.len; i++) /* plain decimal/scientific only: no inf, nan or hex floats */
        if (!strchr("0123456789+-.eE", s.ptr[i]) || s.ptr[i] == 0) goto bad;
    memcpy(buf, s.ptr, (size_t)s.len);
    buf[s.len] = 0;
    char *end;
    double v = strtod(buf, &end);
    if (end == buf || (int64_t)(end - buf) != s.len) goto bad; /* also rejects embedded NULs */
    if (!isfinite(v)) goto bad; /* "1e999" overflows to inf */
    return (res_float){.ok = true, .val = v};
bad:
    return (res_float){.ok = false, .err = ar_concat(ar_concat(AR_LIT("`"), s0), AR_LIT("` isn't a number"))};
}
static bool ar_is_number(ar_str s) { return ar_parse_float(s).ok; }

static ar_str ar_str_quote(ar_str s) {
    ar_sb b = {0};
    ar_sb_quote(&b, s);
    return ar_sb_done(&b);
}

static const char ar_b64[] = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
static ar_str ar_base64(ar_str s) {
    ar_sb b = {0};
    const unsigned char *p = (const unsigned char *)s.ptr;
    for (int64_t i = 0; i < s.len; i += 3) {
        uint32_t v = (uint32_t)p[i] << 16;
        if (i + 1 < s.len) v |= (uint32_t)p[i + 1] << 8;
        if (i + 2 < s.len) v |= p[i + 2];
        ar_sb_byte(&b, ar_b64[(v >> 18) & 63]);
        ar_sb_byte(&b, ar_b64[(v >> 12) & 63]);
        ar_sb_byte(&b, i + 1 < s.len ? ar_b64[(v >> 6) & 63] : '=');
        ar_sb_byte(&b, i + 2 < s.len ? ar_b64[v & 63] : '=');
    }
    return ar_sb_done(&b);
}
static res_str ar_unbase64(ar_str s) {
    ar_sb b = {0};
    uint32_t acc = 0;
    int bits = 0;
    int64_t nsix = 0;
    for (int64_t i = 0; i < s.len; i++) {
        char c = s.ptr[i];
        if (c == '=' || ar_isspace(c)) continue;
        const char *pos = c ? strchr(ar_b64, c) : NULL;
        if (!pos) return (res_str){.ok = false, .err = AR_LIT("that's not base64 (not based)")};
        acc = (acc << 6) | (uint32_t)(pos - ar_b64);
        bits += 6;
        nsix++;
        if (bits >= 8) { bits -= 8; ar_sb_byte(&b, (char)((acc >> bits) & 0xFF)); }
    }
    if (nsix % 4 == 1) return (res_str){.ok = false, .err = AR_LIT("that's not base64 (not based)")};
    return (res_str){.ok = true, .val = ar_sb_done(&b)};
}
