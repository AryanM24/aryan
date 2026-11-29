/* ==== Aryan runtime: files, input, environment ==== */

static ar_str ar_errmsg(const char *what, ar_str path) {
    ar_sb b = {0};
    ar_sb_addc(&b, what);
    ar_sb_addc(&b, " `");
    ar_sb_add(&b, path);
    ar_sb_addc(&b, "`: ");
    ar_sb_addc(&b, strerror(errno));
    return ar_sb_done(&b);
}

static res_str ar_read_file(ar_str path) {
    FILE *f = fopen(ar_cstr(path), "rb");
    if (!f) return (res_str){.ok = false, .err = ar_errmsg("can't open", path)};
    ar_sb b = {0};
    char buf[1 << 16];
    size_t n;
    while ((n = fread(buf, 1, sizeof buf, f)) > 0) ar_sb_add(&b, AR_STR(buf, (int64_t)n));
    bool bad = ferror(f);
    fclose(f);
    if (bad) return (res_str){.ok = false, .err = ar_errmsg("can't read", path)};
    return (res_str){.ok = true, .val = ar_sb_done(&b)};
}
static res_void ar_write_file(ar_str path, ar_str data, bool append) {
    FILE *f = fopen(ar_cstr(path), append ? "ab" : "wb");
    if (!f) return (res_void){.ok = false, .err = ar_errmsg("can't open", path)};
    size_t n = data.len > 0 ? fwrite(data.ptr, 1, (size_t)data.len, f) : 0;
    if (fclose(f) != 0 || n != (size_t)data.len) return (res_void){.ok = false, .err = ar_errmsg("can't write", path)};
    return (res_void){.ok = true};
}
static res_list_str ar_read_lines(ar_str path) {
    res_str r = ar_read_file(path);
    if (!r.ok) return (res_list_str){.ok = false, .err = r.err};
    return (res_list_str){.ok = true, .val = ar_lines(r.val)};
}
static res_list_list_str ar_read_csv(ar_str path) {
    res_str r = ar_read_file(path);
    if (!r.ok) return (res_list_list_str){.ok = false, .err = r.err};
    return (res_list_list_str){.ok = true, .val = ar_parse_csv(r.val)};
}
static bool ar_file_exists(ar_str path) {
    FILE *f = fopen(ar_cstr(path), "rb");
    if (f) fclose(f);
    return f != NULL;
}
static opt_str ar_input(void) {
    fflush(stdout);
    ar_sb b = {0};
    int c;
    bool got = false;
    while ((c = getchar()) != EOF) {
        got = true;
        if (c == '\n') break;
        ar_sb_byte(&b, (char)c);
    }
    if (!got) return (opt_str){0};
    if (b.len && b.p[b.len - 1] == '\r') b.len--;
    return (opt_str){true, ar_sb_done(&b)};
}
static ar_list ar_args(void) {
    ar_list out = {0};
    for (int i = 1; i < ar_argc; i++) ar_push_str(&out, AR_STR(ar_argv[i], (int64_t)strlen(ar_argv[i])));
    return out;
}
static opt_str ar_env(ar_str name) {
    const char *v = getenv(ar_cstr(name));
    if (!v) return (opt_str){0};
    return (opt_str){true, AR_STR(v, (int64_t)strlen(v))};
}
static AR_NORETURN void ar_exit(int64_t code) {
    fflush(stdout);
    exit((int)code);
}
