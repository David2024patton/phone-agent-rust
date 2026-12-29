/* Freestanding libc stubs for the wasm32-unknown-unknown
 * engine build (T-I.14). See src/cshim.rs for the design:
 * the module imports nothing, so the libc surface the
 * tree-sitter C code references at link time is satisfied
 * inside the module. The allocation family lives in Rust
 * (cshim.rs) on top of the module allocator; this file
 * covers the rest.
 *
 * stdio: the only stdio consumers in the linked code are
 * debug and error formatting paths (dot graph printing,
 * query error strings) that the eval path never calls.
 * Output functions therefore accept and discard, file
 * openers fail cleanly, and snprintf is a real (small)
 * formatter because query error reporting writes through
 * it and its return value is checked.
 *
 * This file is compiled only for wasm32 targets, by the
 * crate's build.rs. Native builds use the system libc.
 */
#include <stdarg.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <unistd.h>

/* FILE handles: opaque and never dereferenced here. */
FILE *stdin = NULL;
FILE *stdout = NULL;
FILE *stderr = NULL;

FILE *fopen(const char *path, const char *mode) {
    (void)path; (void)mode;
    return NULL;
}

FILE *fdopen(int fd, const char *mode) {
    (void)fd; (void)mode;
    return NULL;
}

int fclose(FILE *f) { (void)f; return 0; }
int fflush(FILE *f) { (void)f; return 0; }
int fputs(const char *s, FILE *f) { (void)s; (void)f; return 0; }
int fputc(int c, FILE *f) { (void)f; return c; }
int putc(int c, FILE *f) { (void)f; return c; }
int putchar(int c) { return c; }
int puts(const char *s) { (void)s; return 0; }
size_t fwrite(const void *p, size_t sz, size_t n, FILE *f) {
    (void)p; (void)sz; (void)f;
    return n;
}
size_t fread(void *p, size_t sz, size_t n, FILE *f) {
    (void)p; (void)sz; (void)n; (void)f;
    return 0;
}
void perror(const char *s) { (void)s; }

int vfprintf(FILE *f, const char *fmt, va_list ap) {
    (void)f; (void)fmt; (void)ap;
    return 0;
}

int fprintf(FILE *f, const char *fmt, ...) {
    (void)f; (void)fmt;
    return 0;
}

/* A small snprintf: supports %, flags, width, precision,
 * the h, l, ll, z length modifiers, and the conversions
 * d, i, u, x, X, o, c, s, p and %. Float conversions are
 * not supported (nothing linked uses them); they render
 * as 0. The return value follows the C contract: the
 * number of characters that would have been written. */
struct out {
    char *buf;
    size_t cap;
    size_t len;
};

static void outc(struct out *o, char c) {
    if (o->cap > 0 && o->len < o->cap - 1) {
        o->buf[o->len] = c;
    }
    o->len++;
}

static void outpad(struct out *o, int n) {
    while (n-- > 0) outc(o, ' ');
}

static void outnum(struct out *o, unsigned long long v, unsigned base,
                   int upper, int neg, int width, int prec, int zero_pad,
                   int left) {
    char tmp[32];
    int i = 0;
    if (v == 0 && prec != 0) {
        tmp[i++] = '0';
    }
    while (v > 0) {
        unsigned d = (unsigned)(v % base);
        tmp[i++] = (char)(d < 10 ? '0' + (int)d
                                : (upper ? 'A' : 'a') + (int)d - 10);
        v /= base;
    }
    while (i < prec) tmp[i++] = '0';
    int total = i + (neg ? 1 : 0);
    if (!left && !zero_pad) outpad(o, width - total);
    if (neg) outc(o, '-');
    if (!left && zero_pad) {
        while (total < width) { outc(o, '0'); total++; }
    }
    while (i > 0) outc(o, tmp[--i]);
    if (left) outpad(o, width - total);
}

int vsnprintf(char *buf, size_t cap, const char *fmt, va_list ap) {
    struct out o = { buf, cap, 0 };
    for (const char *p = fmt; *p; p++) {
        if (*p != '%') {
            outc(&o, *p);
            continue;
        }
        p++;
        if (*p == '%') { outc(&o, '%'); continue; }
        int left = 0, zero_pad = 0;
        while (*p == '-' || *p == '0' || *p == '+' || *p == ' ' || *p == '#') {
            if (*p == '-') left = 1;
            if (*p == '0') zero_pad = 1;
            p++;
        }
        int width = 0;
        if (*p == '*') { width = va_arg(ap, int); p++; }
        while (*p >= '0' && *p <= '9') { width = width * 10 + (*p - '0'); p++; }
        int prec = -1;
        if (*p == '.') {
            p++;
            prec = 0;
            if (*p == '*') { prec = va_arg(ap, int); p++; }
            while (*p >= '0' && *p <= '9') { prec = prec * 10 + (*p - '0'); p++; }
        }
        int lenmod = 0; /* 0 int, 1 long, 2 long long / size_t */
        if (*p == 'l') { lenmod = 1; p++; if (*p == 'l') { lenmod = 2; p++; } }
        else if (*p == 'h') { p++; if (*p == 'h') p++; }
        else if (*p == 'z' || *p == 't') { lenmod = 2; p++; }
        else if (*p == 'j') { lenmod = 2; p++; }
        char conv = *p;
        switch (conv) {
            case 'd': case 'i': {
                long long v = lenmod == 2 ? va_arg(ap, long long)
                            : lenmod == 1 ? va_arg(ap, long)
                                          : va_arg(ap, int);
                int neg = v < 0;
                unsigned long long u = neg ? (unsigned long long)(-(v + 1)) + 1
                                           : (unsigned long long)v;
                outnum(&o, u, 10, 0, neg, width, prec < 0 ? -1 : prec, zero_pad && prec < 0, left);
                break;
            }
            case 'u': case 'x': case 'X': case 'o': {
                unsigned long long v = lenmod == 2 ? va_arg(ap, unsigned long long)
                                     : lenmod == 1 ? va_arg(ap, unsigned long)
                                                   : va_arg(ap, unsigned int);
                unsigned base = conv == 'u' ? 10 : conv == 'o' ? 8 : 16;
                outnum(&o, v, base, conv == 'X', 0, width, prec, zero_pad && prec < 0, left);
                break;
            }
            case 'p': {
                void *v = va_arg(ap, void *);
                outc(&o, '0'); outc(&o, 'x');
                outnum(&o, (unsigned long long)(uintptr_t)v, 16, 0, 0, 0, -1, 0, 0);
                break;
            }
            case 'c': {
                int c = va_arg(ap, int);
                if (!left) outpad(&o, width - 1);
                outc(&o, (char)c);
                if (left) outpad(&o, width - 1);
                break;
            }
            case 's': {
                const char *s = va_arg(ap, const char *);
                if (s == NULL) s = "(null)";
                size_t n = strlen(s);
                if (prec >= 0 && (size_t)prec < n) n = (size_t)prec;
                if (!left) outpad(&o, width - (int)n);
                for (size_t i = 0; i < n; i++) outc(&o, s[i]);
                if (left) outpad(&o, width - (int)n);
                break;
            }
            case 'f': case 'F': case 'e': case 'E': case 'g': case 'G': case 'a': case 'A': {
                (void)va_arg(ap, double);
                outc(&o, '0');
                break;
            }
            case '\0':
                p--;
                break;
            default:
                outc(&o, '%');
                outc(&o, conv);
                break;
        }
    }
    if (cap > 0) {
        size_t end = o.len < cap ? o.len : cap - 1;
        buf[end] = '\0';
    }
    return (int)o.len;
}

int snprintf(char *buf, size_t cap, const char *fmt, ...) {
    va_list ap;
    va_start(ap, fmt);
    int r = vsnprintf(buf, cap, fmt, ap);
    va_end(ap);
    return r;
}

int sprintf(char *buf, const char *fmt, ...) {
    va_list ap;
    va_start(ap, fmt);
    int r = vsnprintf(buf, (size_t)-1, fmt, ap);
    va_end(ap);
    return r;
}

int dup(int fd) { (void)fd; return -1; }
int close(int fd) { (void)fd; return -1; }

clock_t clock(void) { return 0; }
time_t time(time_t *t) { if (t) *t = 0; return 0; }
int clock_gettime(int clk, struct timespec *ts) {
    (void)clk;
    if (ts) { ts->tv_sec = 0; ts->tv_nsec = 0; }
    return 0;
}

int atoi(const char *s) { return (int)strtol(s, NULL, 10); }

long strtol(const char *s, char **end, int base) {
    while (*s == ' ' || *s == '\t' || *s == '\n') s++;
    int neg = 0;
    if (*s == '-') { neg = 1; s++; } else if (*s == '+') s++;
    if ((base == 0 || base == 16) && s[0] == '0' && (s[1] == 'x' || s[1] == 'X')) {
        base = 16; s += 2;
    } else if (base == 0) {
        base = (*s == '0') ? 8 : 10;
    }
    long v = 0;
    for (;;) {
        int d;
        if (*s >= '0' && *s <= '9') d = *s - '0';
        else if (*s >= 'a' && *s <= 'z') d = *s - 'a' + 10;
        else if (*s >= 'A' && *s <= 'Z') d = *s - 'A' + 10;
        else break;
        if (d >= base) break;
        v = v * base + d;
        s++;
    }
    if (end) *end = (char *)s;
    return neg ? -v : v;
}

unsigned long strtoul(const char *s, char **end, int base) {
    return (unsigned long)strtol(s, end, base);
}

double strtod(const char *s, char **end) {
    (void)s;
    if (end) *end = (char *)s;
    return 0;
}

long labs(long v) { return v < 0 ? -v : v; }

void abort(void) { __builtin_trap(); }
void exit(int code) { (void)code; __builtin_trap(); }
