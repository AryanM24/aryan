/* ==== Aryan runtime: data crunching ==== */

static inline double ar_num_at(ar_list l, int64_t i, int kind) {
    return kind == AR_FLOAT ? AR_LDATA(l, double)[i] : (double)AR_LDATA(l, int64_t)[i];
}
static int64_t ar_sum_i(ar_list l) {
    uint64_t s = 0;
    for (int64_t i = 0; i < l.len; i++) s += (uint64_t)AR_LDATA(l, int64_t)[i];
    return (int64_t)s;
}
static double ar_sum_f(ar_list l) { /* Kahan-compensated, so long columns stay accurate */
    double s = 0, c = 0;
    for (int64_t i = 0; i < l.len; i++) {
        double y = AR_LDATA(l, double)[i] - c, t = s + y;
        c = (t - s) - y;
        s = t;
    }
    return s;
}
static int64_t ar_sum_b(ar_list l) {
    int64_t s = 0;
    for (int64_t i = 0; i < l.len; i++) s += AR_LDATA(l, bool)[i];
    return s;
}
static int64_t ar_prod_i(ar_list l) {
    uint64_t s = 1;
    for (int64_t i = 0; i < l.len; i++) s *= (uint64_t)AR_LDATA(l, int64_t)[i];
    return (int64_t)s;
}
static double ar_prod_f(ar_list l) {
    double s = 1;
    for (int64_t i = 0; i < l.len; i++) s *= AR_LDATA(l, double)[i];
    return s;
}
static int ar_dcmp(const void *a, const void *b) {
    double x = *(const double *)a, y = *(const double *)b;
    return (x > y) - (x < y);
}
enum { AR_MEAN, AR_MEDIAN, AR_VARIANCE, AR_STDDEV, AR_PERCENTILE };
static double ar_stat(ar_list l, int kind, int which, double p, int line) {
    int64_t n = l.len;
    if (n == 0) return NAN;
    if (which == AR_MEAN) {
        double s = 0;
        for (int64_t i = 0; i < n; i++) s += ar_num_at(l, i, kind);
        return s / (double)n;
    }
    if (which == AR_VARIANCE || which == AR_STDDEV) { /* Welford, population variance */
        double mean = 0, m2 = 0;
        for (int64_t i = 0; i < n; i++) {
            double x = ar_num_at(l, i, kind), d = x - mean;
            mean += d / (double)(i + 1);
            m2 += d * (x - mean);
        }
        double var = m2 / (double)n;
        return which == AR_STDDEV ? sqrt(var) : var;
    }
    if (which == AR_PERCENTILE && !(p >= 0 && p <= 100)) ar_panic(line, "percentile must be between 0 and 100, got %g", p);
    double *d = ar_xmalloc((size_t)n * sizeof(double));
    for (int64_t i = 0; i < n; i++) d[i] = ar_num_at(l, i, kind);
    qsort(d, (size_t)n, sizeof(double), ar_dcmp);
    double r;
    if (which == AR_MEDIAN) r = n % 2 ? d[n / 2] : (d[n / 2 - 1] + d[n / 2]) / 2.0;
    else { /* linear interpolation, like numpy's default */
        double pos = p / 100.0 * (double)(n - 1);
        int64_t lo = (int64_t)floor(pos), hi = lo + 1 < n ? lo + 1 : lo;
        r = d[lo] + (d[hi] - d[lo]) * (pos - (double)lo);
    }
    free(d);
    return r;
}
/* values more than 2 standard deviations from the mean: kinda sus */
static ar_list ar_sus(ar_list l, int kind) {
    double mean = ar_stat(l, kind, AR_MEAN, 0, 0), sd = ar_stat(l, kind, AR_STDDEV, 0, 0);
    ar_list out = ar_list_alloc(l.len, 8);
    for (int64_t i = 0; i < l.len; i++)
        if (sd > 0 && fabs(ar_num_at(l, i, kind) - mean) > 2 * sd)
            memcpy(AR_LPTR(out, out.len++, 8), AR_LPTR(l, i, 8), 8);
    return out;
}

/* ---- CSV (RFC 4180-ish: quotes, "" escapes, newlines inside quotes, CRLF) ---- */
static ar_list ar_parse_csv(ar_str s) {
    ar_list rows = {0}, row = {0};
    ar_sb field = {0};
    bool inq = false, any = false;
    for (int64_t i = 0; i < s.len; i++) {
        char c = s.ptr[i];
        if (inq) {
            if (c == '"') {
                if (i + 1 < s.len && s.ptr[i + 1] == '"') { ar_sb_byte(&field, '"'); i++; }
                else inq = false;
            } else ar_sb_byte(&field, c);
        } else if (c == '"') { inq = true; any = true; }
        else if (c == ',') {
            ar_push_str(&row, ar_sb_done(&field));
            field = (ar_sb){0};
            any = true;
        } else if (c == '\n' || c == '\r') {
            if (c == '\r' && i + 1 < s.len && s.ptr[i + 1] == '\n') i++;
            if (any || field.len) {
                ar_push_str(&row, ar_sb_done(&field));
                ar_list_push(&rows, &row, sizeof(ar_list), NULL);
            }
            row = (ar_list){0};
            field = (ar_sb){0};
            any = false;
        } else { ar_sb_byte(&field, c); any = true; }
    }
    if (any || field.len) {
        ar_push_str(&row, ar_sb_done(&field));
        ar_list_push(&rows, &row, sizeof(ar_list), NULL);
    }
    return rows;
}
static ar_str ar_to_csv(ar_list rows) {
    ar_sb b = {0};
    for (int64_t r = 0; r < rows.len; r++) {
        ar_list row = AR_LDATA(rows, ar_list)[r];
        for (int64_t c = 0; c < row.len; c++) {
            if (c) ar_sb_byte(&b, ',');
            ar_str f = AR_LDATA(row, ar_str)[c];
            bool q = f.len > 0 && (memchr(f.ptr, ',', (size_t)f.len) || memchr(f.ptr, '"', (size_t)f.len) ||
                                   memchr(f.ptr, '\n', (size_t)f.len) || memchr(f.ptr, '\r', (size_t)f.len));
            if (row.len == 1 && f.len == 0) q = true; /* a lone empty field must be written "" or the row vanishes */
            if (!q) { ar_sb_add(&b, f); continue; }
            ar_sb_byte(&b, '"');
            for (int64_t i = 0; i < f.len; i++) {
                if (f.ptr[i] == '"') ar_sb_byte(&b, '"');
                ar_sb_byte(&b, f.ptr[i]);
            }
            ar_sb_byte(&b, '"');
        }
        ar_sb_byte(&b, '\n');
    }
    return ar_sb_done(&b);
}

/* ---- pretty tables ---- */
static void ar_rule(ar_sb *b, const int64_t *w, int64_t cols, const char *l, const char *m, const char *r) {
    ar_sb_addc(b, l);
    for (int64_t c = 0; c < cols; c++) {
        for (int64_t i = 0; i < w[c] + 2; i++) ar_sb_addc(b, "\xe2\x94\x80");
        ar_sb_addc(b, c + 1 < cols ? m : r);
    }
    ar_sb_byte(b, '\n');
}
/* rows: [[str]]; the first row is the header */
static void ar_table(ar_list rows) {
    if (rows.len == 0) { ar_print(AR_LIT("(empty table)"), true); return; }
    int64_t cols = 0;
    for (int64_t r = 0; r < rows.len; r++) {
        int64_t n = AR_LDATA(rows, ar_list)[r].len;
        if (n > cols) cols = n;
    }
    if (cols == 0) { ar_print(AR_LIT("(empty table)"), true); return; }
    int64_t *w = calloc((size_t)cols, sizeof(int64_t));
    bool *num = ar_xmalloc((size_t)cols);
    for (int64_t c = 0; c < cols; c++) num[c] = rows.len > 1;
    for (int64_t r = 0; r < rows.len; r++) {
        ar_list row = AR_LDATA(rows, ar_list)[r];
        for (int64_t c = 0; c < row.len; c++) {
            ar_str cell = AR_LDATA(row, ar_str)[c];
            int64_t n = ar_str_len(cell);
            if (n > w[c]) w[c] = n;
            if (r > 0 && cell.len && !ar_is_number(cell)) num[c] = false;
        }
    }
    ar_sb b = {0};
    ar_rule(&b, w, cols, "\xe2\x94\x8c", "\xe2\x94\xac", "\xe2\x94\x90");
    for (int64_t r = 0; r < rows.len; r++) {
        ar_list row = AR_LDATA(rows, ar_list)[r];
        ar_sb_addc(&b, "\xe2\x94\x82");
        for (int64_t c = 0; c < cols; c++) {
            ar_str cell = c < row.len ? AR_LDATA(row, ar_str)[c] : AR_LIT("");
            int64_t pad = w[c] - ar_str_len(cell);
            ar_sb_byte(&b, ' ');
            if (num[c] && r > 0) for (int64_t i = 0; i < pad; i++) ar_sb_byte(&b, ' ');
            ar_sb_add(&b, cell);
            if (!(num[c] && r > 0)) for (int64_t i = 0; i < pad; i++) ar_sb_byte(&b, ' ');
            ar_sb_addc(&b, " \xe2\x94\x82");
        }
        ar_sb_byte(&b, '\n');
        if (r == 0 && rows.len > 1) ar_rule(&b, w, cols, "\xe2\x94\x9c", "\xe2\x94\xbc", "\xe2\x94\xa4");
    }
    ar_rule(&b, w, cols, "\xe2\x94\x94", "\xe2\x94\xb4", "\xe2\x94\x98");
    ar_print(ar_sb_done(&b), false);
    free(w);
    free(num);
}

/* a text bar chart: one bar per (label, value) */
static void ar_bars(ar_list labels, ar_list values, int kind) {
    double mx = 0;
    int64_t lw = 0;
    for (int64_t i = 0; i < values.len; i++) {
        double v = ar_num_at(values, i, kind);
        if (v > mx) mx = v;
    }
    for (int64_t i = 0; i < labels.len; i++) {
        int64_t n = ar_str_len(AR_LDATA(labels, ar_str)[i]);
        if (n > lw) lw = n;
    }
    ar_sb b = {0};
    for (int64_t i = 0; i < values.len && i < labels.len; i++) {
        ar_str lab = AR_LDATA(labels, ar_str)[i];
        double v = ar_num_at(values, i, kind);
        ar_sb_add(&b, ar_pad(lab, lw, AR_LIT(" "), false));
        ar_sb_addc(&b, " \xe2\x94\x82");
        int64_t n = mx > 0 && v > 0 ? (int64_t)(v / mx * 40.0 + 0.5) : 0;
        for (int64_t k = 0; k < n; k++) ar_sb_addc(&b, "\xe2\x96\x88");
        ar_sb_byte(&b, ' ');
        if (kind == AR_FLOAT) ar_sb_float(&b, v); else ar_sb_int(&b, (int64_t)v);
        ar_sb_byte(&b, '\n');
    }
    ar_print(ar_sb_done(&b), false);
}
