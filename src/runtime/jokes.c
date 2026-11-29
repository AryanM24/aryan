/* ==== Aryan runtime: the important stuff ==== */

static const char *const ar_flash[] = {
    "        .-\"\"\"-.\n"
    "       /  _ _  \\        \xe2\x80\x9c MOM \xe2\x80\x9d\n"
    "       | (o)(o) |   <3 forever <3\n"
    "        \\  ^   /\n"
    "         '---'\n",

    "           |\n"
    "         \\ | /       ~ NO RAGRETS ~\n"
    "       '--(X)--'\n"
    "         / | \\\n"
    "           |\n",

    "     ,     ,\n"
    "    (\\____/)      COMPILED\n"
    "     (_oo_)        FIRST\n"
    "       (O)         TRY\n"
    "     __||__    \\)\n"
    "  []/______\\[] /\n",

    "      ___\n"
    "     /   \\          \xe2\x9a\x93  ARYAN  \xe2\x9a\x93\n"
    "     \\___/      segfault-free since day 1\n"
    "    ---|---\n"
    "   \\   |   /\n"
    "    \\__|__/\n",

    "   .-~~-.--.\n"
    "  :         )      tramp stamp.exe\n"
    "  :  ~~~~~ :        (sorry mom)\n"
    "   `-.__.-'\n",
};

/* Tatted(): get some random flash ink. Absolutely no reason to call this. */
static void ar_tatted_flash(void) {
    size_t n = sizeof ar_flash / sizeof ar_flash[0];
    const char *art = ar_flash[ar_rand_u64() % n];
    fflush(stdout);
    fputs("bzzzzzzzt \xf0\x9f\x96\x8b\xef\xb8\x8f\n", stderr);
    fputs(art, stdout);
    fputs("(it's permanent now. no takebacks.)\n", stdout);
}

/* Tatted(x): ink any text in 𝔣𝔯𝔞𝔨𝔱𝔲𝔯 blackletter, like a real neck tattoo */
static ar_str ar_tatted(ar_str s) {
    static const uint32_t upper_exceptions[26] = {
        ['C' - 'A'] = 0x212D, ['H' - 'A'] = 0x210C, ['I' - 'A'] = 0x2111, ['R' - 'A'] = 0x211C, ['Z' - 'A'] = 0x2128,
    };
    ar_sb b = {0};
    for (int64_t i = 0; i < s.len;) {
        unsigned char c = (unsigned char)s.ptr[i];
        int n = ar_u8len(c);
        if (i + n > s.len) n = (int)(s.len - i);
        if (c >= 'a' && c <= 'z') ar_u8put(&b, 0x1D51E + (uint32_t)(c - 'a'));
        else if (c >= 'A' && c <= 'Z') {
            uint32_t ex = upper_exceptions[c - 'A'];
            ar_u8put(&b, ex ? ex : 0x1D504 + (uint32_t)(c - 'A'));
        } else ar_sb_add(&b, AR_STR(s.ptr + i, n));
        i += n;
    }
    return ar_sb_done(&b);
}

static const char *const ar_npc_lines[] = {
    "I used to be an adventurer like you, then I took a null pointer to the knee.",
    "Nice weather we're having. Must be the fresh air from all those compiled binaries.",
    "Have you heard? They say Aryan has no null. Spooky.",
    "Stay a while and listen. Actually no, I have a standup in 5.",
    "You've been coding for 9 hours. Have you considered touch_grass()?",
    "I sell potions. Mostly cold brew. +10 focus, -3 sleep.",
    "Your code compiled on the first try? ...that's how they get you.",
    "I'm just here so I don't get fined.",
    "Wanna see my collection of semicolons? Aryan doesn't need them anymore.",
    "Hello there. I have exactly one line of dialogue and this is it.",
};
static ar_str ar_npc(void) {
    const char *s = ar_npc_lines[ar_rand_u64() % (sizeof ar_npc_lines / sizeof ar_npc_lines[0])];
    return AR_STR(s, (int64_t)strlen(s));
}

static const char *const ar_yap_words[] = {
    "basically", "literally", "lowkey", "synergy", "vibes", "actually", "honestly", "bro", "the", "data",
    "pipeline", "blockchain", "circle", "back", "fr", "unironically", "kinda", "deadass", "leverage", "moment",
    "ngl", "big", "if", "true", "core", "aesthetic", "main", "character", "energy", "ratio",
};
/* yap(n): n words of meaningless filler. Great for test data and meetings. */
static ar_str ar_yap(int64_t n) {
    ar_sb b = {0};
    size_t k = sizeof ar_yap_words / sizeof ar_yap_words[0];
    for (int64_t i = 0; i < n; i++) {
        if (i) ar_sb_byte(&b, ' ');
        ar_sb_addc(&b, ar_yap_words[ar_rand_u64() % k]);
    }
    return ar_sb_done(&b);
}

/* aura(x): a deterministic, scientifically meaningless aura score from -9999 to 9999 */
static int64_t ar_aura(ar_str s) {
    uint64_t h = ar_hash(&s, AR_STR);
    return (int64_t)(h % 19999) - 9999;
}

static ar_str ar_rizz(ar_str s) {
    ar_sb b = {0};
    bool start = true;
    for (int64_t i = 0; i < s.len; i++) {
        char c = s.ptr[i];
        if (start && c >= 'a' && c <= 'z') c -= 32;
        start = ar_isspace(c);
        ar_sb_byte(&b, c);
    }
    ar_sb_addc(&b, " \xf0\x9f\x98\x8f");
    return ar_sb_done(&b);
}

static AR_NORETURN void ar_skill_issue(ar_str msg, int line) {
    ar_die(1, line, "\xf0\x9f\x92\x80 skill issue", "%.*s", (int)msg.len, msg.ptr);
}
static void ar_no_cap(bool ok, ar_str msg, int line) {
    if (!ok) ar_die(1, line, "\xf0\x9f\xa7\xa2 cap detected", "%.*s", (int)msg.len, msg.ptr);
}
static void ar_bruh(ar_str msg, int line) {
    fflush(stdout);
    fprintf(stderr, "\xf0\x9f\x98\x91 bruh (line %d): %.*s\n", line, (int)msg.len, msg.ptr);
}
