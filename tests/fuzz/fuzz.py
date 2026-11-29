#!/usr/bin/env python3
"""Differential fuzzer for the Aryan compiler.

Generates random well-typed Aryan programs together with the output a Python
oracle says they must print, runs them through the compiler and compares.

Usage:
    python3 tests/fuzz/fuzz.py --iters 500 --seed 1 [--aryan PATH] [--safe]
                               [--keep] [--jobs N] [--no-reduce]
"""
import argparse
import os
import random
import re
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))

MAXI = (1 << 63) - 1
MINI = -(1 << 63)


# ---------------------------------------------------------------- oracle ints
class Invalid(Exception):
    """Raised by the oracle when a program would hit undefined behaviour
    (division by zero, bad index, ...). Used to discard reduction candidates."""


def wrap(v):
    v &= (1 << 64) - 1
    return v - (1 << 64) if v >> 63 else v


def cdiv(a, b):
    if b == 0 or (a == MINI and b == -1):
        raise Invalid("div")
    q = abs(a) // abs(b)
    return q if (a < 0) == (b < 0) else -q


def crem(a, b):
    return a - b * cdiv(a, b)


def ipow(a, k):
    r = 1
    for _ in range(k):
        r = wrap(r * a)
    return r


def fmt(v):
    if isinstance(v, bool):
        return "yep" if v else "nope"
    if isinstance(v, int):
        return str(v)
    if isinstance(v, str):
        return '"' + v + '"'
    if isinstance(v, list):
        return "[" + ", ".join(fmt(x) for x in v) + "]"
    if isinstance(v, dict):
        return "{" + ", ".join(fmt(k) + ": " + fmt(x) for k, x in v.items()) + "}"
    if v is None:
        return "nothing"
    raise TypeError(v)


def fmt_top(v):
    return v if isinstance(v, str) else fmt(v)


def litsrc(v):
    if v == MINI:
        return "(-9223372036854775807 - 1)"
    return "(%d)" % v if v < 0 else str(v)


class Chunk:
    """One top-level piece of a program: source text and an oracle function
    that mutates the shared env dict and returns the lines it prints."""

    def __init__(self, src, run):
        self.src = src
        self.run = run


CMPS = {
    "<": lambda a, b: a < b, ">": lambda a, b: a > b,
    "<=": lambda a, b: a <= b, ">=": lambda a, b: a >= b,
    "==": lambda a, b: a == b, "!=": lambda a, b: a != b,
}
ARITH = {
    "+": lambda a, b: wrap(a + b),
    "-": lambda a, b: wrap(a - b),
    "*": lambda a, b: wrap(a * b),
}


def pyslice(L, a, b):
    return L[a:b]


# ------------------------------------------------------------------ generator
class Gen:
    def __init__(self, rng):
        self.r = rng
        self.n = 0
        self.ints = []        # readable global int names
        self.lists = []       # readable global list names
        self.mut_ints = []    # brew int names
        self.mut_lists = []   # brew list names
        self.env = {}         # live values while generating

    def fresh(self, p="v"):
        self.n += 1
        return "%s%d" % (p, self.n)

    # ---- literals
    def lit(self):
        r = self.r.random()
        if r < 0.55:
            v = self.r.randint(-9, 20)
        elif r < 0.75:
            v = self.r.randint(-1000, 1000)
        elif r < 0.9:
            v = self.r.choice([MAXI, MINI, MAXI - 1, MINI + 1, 1 << 32, 1 << 31,
                               3037000500, -3037000500, 1 << 62, -(1 << 62)])
        else:
            v = self.r.randint(-10 ** 12, 10 ** 12)
        return litsrc(v), (lambda e, v=v: v)

    def small_nz(self):
        k = self.r.choice([2, 3, 4, 5, 7, 9, 10, -2, -3, -4, -7])
        return k

    # ---- int expressions: return (src, fn(env) -> int)
    def gi(self, d, loc=(), lam=False, glob=True):
        r = self.r
        opts = ["lit"]
        if glob and self.ints:
            opts += ["var"] * 3
        if loc:
            opts += ["loc"] * 4
        if d > 0:
            opts += ["bin"] * 6 + ["div", "tern", "neg", "minmax", "pow"]
            if not lam and glob and self.lists:
                opts += ["list"] * 3
        k = r.choice(opts)
        if k == "lit":
            return self.lit()
        if k == "var":
            nm = r.choice(self.ints)
            return nm, (lambda e, nm=nm: e[nm])
        if k == "loc":
            nm = r.choice(loc)
            return nm, (lambda e, nm=nm: e[nm])
        if k == "bin":
            op = r.choice(list(ARITH))
            a, fa = self.gi(d - 1, loc, lam, glob)
            b, fb = self.gi(d - 1, loc, lam, glob)
            f = ARITH[op]
            return "(%s %s %s)" % (a, op, b), (lambda e: f(fa(e), fb(e)))
        if k == "div":
            op = r.choice(["/", "%"])
            a, fa = self.gi(d - 1, loc, lam, glob)
            cands = [n for n in self.ints if self.env.get(n) not in (0, -1)] if glob else []
            if cands and r.random() < 0.3:
                nm = r.choice(cands)
                bsrc, fb = nm, (lambda e, nm=nm: e[nm])
            else:
                kk = self.small_nz()
                bsrc, fb = litsrc(kk), (lambda e, kk=kk: kk)
            f = cdiv if op == "/" else crem
            return "(%s %s %s)" % (a, op, bsrc), (lambda e: f(fa(e), fb(e)))
        if k == "tern":
            c, fc = self.gb(d - 1, loc, lam, glob)
            a, fa = self.gi(d - 1, loc, lam, glob)
            b, fb = self.gi(d - 1, loc, lam, glob)
            return "(%s ? %s : %s)" % (c, a, b), (lambda e: fa(e) if fc(e) else fb(e))
        if k == "neg":
            a, fa = self.gi(d - 1, loc, lam, glob)
            return "(-%s)" % a, (lambda e: wrap(-fa(e)))
        if k == "minmax":
            nm = r.choice(["min", "max"])
            a, fa = self.gi(d - 1, loc, lam, glob)
            b, fb = self.gi(d - 1, loc, lam, glob)
            f = min if nm == "min" else max
            return "%s(%s, %s)" % (nm, a, b), (lambda e: f(fa(e), fb(e)))
        if k == "pow":
            a, fa = self.gi(d - 1, loc, lam, glob)
            kk = r.randint(0, 5)
            return "(%s ^ %d)" % (a, kk), (lambda e: ipow(fa(e), kk))
        return self.gi_list(d)

    def gi_list(self, d):
        r = self.r
        L, fl = self.gl(d - 1)
        k = r.choice(["sum", "len", "max", "min", "idx", "reduce", "count", "product",
                      "pipe", "first", "red2"])
        if k == "sum":
            s = r.choice(["sum(%s)" % L, "%s.sum" % L])
            return s, (lambda e: wrap(sum(fl(e))))
        if k == "len":
            s = r.choice(["len(%s)" % L, "%s.len" % L])
            return s, (lambda e: len(fl(e)))
        if k in ("max", "min"):
            f = max if k == "max" else min
            return "(%s(%s) ?? 0)" % (k, L), (lambda e: f(fl(e)) if fl(e) else 0)
        if k == "idx":
            ie, fi = self.gi(max(d - 2, 0))

            def f(e):
                lst = fl(e)
                if not lst:
                    raise Invalid("empty")
                return lst[crem(fi(e), len(lst))]
            return "%s[%s %% len(%s)]" % (L, ie, L), f
        if k == "first":
            return "(%s.first ?? 7)" % L, (lambda e: fl(e)[0] if fl(e) else 7)
        if k == "count":
            p, fp = self.gpred(["x"])
            return "count(%s, %s)" % (L, p[0]), (lambda e: sum(1 for v in fl(e) if fp(e, v)))
        if k == "product":
            def f(e):
                p = 1
                for v in fl(e):
                    p = wrap(p * v)
                return p
            return "product(%s)" % L, f
        if k == "pipe":
            m, fm = self.gmap()
            return "(%s |> map(%s) |> sum)" % (L, m), (lambda e: wrap(sum(fm(e, v) for v in fl(e))))
        # reduce
        init, fi = self.gi(0)
        if k == "red2" or r.random() < 0.5:
            op = r.choice(["+", "-", "*"])
            f2 = ARITH[op]
            src = r.choice(["reduce(%s, %s, _ %s _)", "fold(%s, %s, _ %s _)"]) % (L, init, op)

            def f(e):
                acc = fi(e)
                for v in fl(e):
                    acc = f2(acc, v)
                return acc
            return src, f
        body, fb = self.gi(2, ("a", "b"), True, True)

        def f(e):
            acc = fi(e)
            e2 = dict(e)
            for v in fl(e):
                e2["a"], e2["b"] = acc, v
                acc = fb(e2)
            return acc
        return "reduce(%s, %s, |a, b| %s)" % (L, init, body), f

    # ---- bool expressions
    def gb(self, d, loc=(), lam=False, glob=True):
        r = self.r
        opts = ["cmp"] * 4
        if d > 0:
            opts += ["and", "or", "not", "par"]
            if not lam and glob and self.lists:
                opts += ["in"]
        k = r.choice(opts)
        if k == "cmp":
            a, fa = self.gi(max(d - 1, 0), loc, lam, glob)
            b, fb = self.gi(max(d - 1, 0), loc, lam, glob)
            op = r.choice(list(CMPS))
            f = CMPS[op]
            return "(%s %s %s)" % (a, op, b), (lambda e: f(fa(e), fb(e)))
        if k in ("and", "or"):
            a, fa = self.gb(d - 1, loc, lam, glob)
            b, fb = self.gb(d - 1, loc, lam, glob)
            if k == "and":
                return "(%s and %s)" % (a, b), (lambda e: fa(e) and fb(e))
            return "(%s or %s)" % (a, b), (lambda e: fa(e) or fb(e))
        if k == "not":
            a, fa = self.gb(d - 1, loc, lam, glob)
            return "(not %s)" % a, (lambda e: not fa(e))
        if k == "par":
            a, fa = self.gi(max(d - 1, 0), loc, lam, glob)
            nm = r.choice(["even", "odd"])
            return "%s(%s)" % (nm, a), (lambda e: fa(e) % 2 == (0 if nm == "even" else 1))
        a, fa = self.gi(0, loc, lam, glob)
        L, fl = self.gl(0)
        return "(%s in %s)" % (a, L), (lambda e: fa(e) in fl(e))

    # ---- lambdas
    def gmap(self):
        """returns (arg_src, fn(e, v))"""
        r = self.r
        if r.random() < 0.5:
            op = r.choice(["+", "-", "*", "/", "%"])
            kk = self.small_nz() if op in "/%" else self.r.randint(-9, 9)
            ks = litsrc(kk)
            if op in "/%":
                f = cdiv if op == "/" else crem
            else:
                f = ARITH[op]
            if op in "+*" and r.random() < 0.5:
                return "%s %s _" % (ks, op), (lambda e, v: f(kk, v))
            return "_ %s %s" % (op, ks), (lambda e, v: f(v, kk))
        body, fb = self.gi(r.randint(1, 3), ("x",), True, True)

        def f(e, v):
            e2 = dict(e)
            e2["x"] = v
            return fb(e2)
        return "|x| %s" % body, f

    def gpred(self, names=("x",)):
        """returns ((arg_src,), fn(e, v))"""
        r = self.r
        if r.random() < 0.5:
            op = r.choice(list(CMPS))
            kk = r.randint(-5, 15)
            f = CMPS[op]
            return ("_ %s %s" % (op, litsrc(kk)),), (lambda e, v: f(v, kk))
        body, fb = self.gb(r.randint(1, 2), ("x",), True, True)

        def f(e, v):
            e2 = dict(e)
            e2["x"] = v
            return fb(e2)
        return ("|x| %s" % body,), f

    # ---- list expressions: return (src atom, fn(env) -> list)
    def gl(self, d):
        r = self.r
        opts = ["var"] * 3 if self.lists else []
        opts += ["lit"] * 2 + ["range"]
        if d > 0:
            opts += ["concat", "slice", "unary", "take", "drop", "map", "filter",
                     "scal", "vec", "mask", "cum", "map", "filter", "unary"]
        k = r.choice(opts)
        if k == "var":
            nm = r.choice(self.lists)
            return nm, (lambda e, nm=nm: e[nm])
        if k == "lit":
            parts = [self.gi(min(d, 1)) for _ in range(r.randint(1, 5))]
            src = "[" + ", ".join(p[0] for p in parts) + "]"
            return src, (lambda e: [p[1](e) for p in parts])
        if k == "range":
            a = r.randint(-3, 6)
            b = a + r.randint(-1, 9)
            if r.random() < 0.5:
                return "(%d..%d)" % (a, b), (lambda e: list(range(a, b)))
            return "(%d..=%d)" % (a, b), (lambda e: list(range(a, b + 1)))
        if k == "concat":
            a, fa = self.gl(d - 1)
            b, fb = self.gl(d - 1)
            return "(%s ++ %s)" % (a, b), (lambda e: fa(e) + fb(e))
        if k == "slice":
            a, fa = self.gl(d - 1)
            lo = r.randint(-8, 8)
            hi = r.randint(-8, 10)
            form = r.choice(["both", "hi", "lo"])
            if form == "both":
                return "%s[%d..%d]" % (a, lo, hi), (lambda e: fa(e)[lo:hi])
            if form == "hi":
                return "%s[..%d]" % (a, hi), (lambda e: fa(e)[:hi])
            return "%s[%d..]" % (a, lo), (lambda e: fa(e)[lo:])
        if k == "unary":
            a, fa = self.gl(d - 1)
            nm = r.choice(["reverse", "sort", "sort_desc", "unique"])
            if nm == "reverse":
                f = lambda e: fa(e)[::-1]
            elif nm == "sort":
                f = lambda e: sorted(fa(e))
            elif nm == "sort_desc":
                f = lambda e: sorted(fa(e), reverse=True)
            else:
                def f(e):
                    seen, out = set(), []
                    for v in fa(e):
                        if v not in seen:
                            seen.add(v)
                            out.append(v)
                    return out
            src = r.choice(["%s(%s)" % (nm, a), "%s.%s" % (a, nm)])
            return src, f
        if k in ("take", "drop"):
            a, fa = self.gl(d - 1)
            n = r.randint(0, 9)
            if k == "take":
                return r.choice(["take(%s, %d)", "%s.take(%d)"]) % (a, n), (lambda e: fa(e)[:n])
            return r.choice(["drop(%s, %d)", "%s.drop(%d)"]) % (a, n), (lambda e: fa(e)[n:])
        if k == "map":
            a, fa = self.gl(d - 1)
            m, fm = self.gmap()
            src = r.choice(["map(%s, %s)", "%s.map(%s)"]) % (a, m)
            return src, (lambda e: [fm(e, v) for v in fa(e)])
        if k == "filter":
            a, fa = self.gl(d - 1)
            (p,), fp = self.gpred()
            nm = r.choice(["filter", "select", "reject"])
            keep = nm != "reject"
            src = r.choice(["%s(%s, %s)" % (nm, a, p), "%s.%s(%s)" % (a, nm, p)])
            return src, (lambda e: [v for v in fa(e) if bool(fp(e, v)) == keep])
        if k == "scal":
            a, fa = self.gl(d - 1)
            op = r.choice(["+", "-", "*"])
            ks, fk = self.gi(0)
            f = ARITH[op]
            if op in "+*" and r.random() < 0.3:
                return "(%s %s %s)" % (ks, op, a), (lambda e: [f(fk(e), v) for v in fa(e)])
            return "(%s %s %s)" % (a, op, ks), (lambda e: [f(v, fk(e)) for v in fa(e)])
        if k == "vec":
            a, fa = self.gl(d - 1)
            op = r.choice(["+", "-", "*"])
            f = ARITH[op]
            form = r.choice(["self", "rev", "sort", "map"])
            if form == "self":
                b, fb = a, fa
            elif form == "rev":
                b, fb = "reverse(%s)" % a, (lambda e: fa(e)[::-1])
            elif form == "sort":
                b, fb = "sort(%s)" % a, (lambda e: sorted(fa(e)))
            else:
                m, fm = self.gmap()
                b, fb = "map(%s, %s)" % (a, m), (lambda e: [fm(e, v) for v in fa(e)])
            return "(%s %s %s)" % (a, op, b), (lambda e: [f(x, y) for x, y in zip(fa(e), fb(e))])
        if k == "mask":
            a, fa = self.gl(d - 1)
            op = r.choice(list(CMPS))
            kk = r.randint(-5, 15)
            f = CMPS[op]
            if r.random() < 0.3:
                op2 = r.choice(list(CMPS))
                kk2 = r.randint(-5, 15)
                f2 = CMPS[op2]
                return ("%s[(%s %s %s) and (%s %s %s)]" % (a, a, op, litsrc(kk), a, op2, litsrc(kk2)),
                        (lambda e: [v for v in fa(e) if f(v, kk) and f2(v, kk2)]))
            if r.random() < 0.3:
                m = self.small_nz()
                if m < 0:
                    m = -m
                return ("%s[(%s %% %d) == 0]" % (a, a, m),
                        (lambda e: [v for v in fa(e) if crem(v, m) == 0]))
            return "%s[%s %s %s]" % (a, a, op, litsrc(kk)), (lambda e: [v for v in fa(e) if f(v, kk)])
        if k == "cum":
            a, fa = self.gl(d - 1)

            def f(e):
                out, s = [], 0
                for v in fa(e):
                    s = wrap(s + v)
                    out.append(s)
                return out
            return "cumsum(%s)" % a, f
        raise AssertionError(k)

    # ---- chunks
    def show(self):
        r = self.r
        k = r.choice(["int", "int", "list", "list", "bool", "interp", "opt"])
        if k == "int":
            s, f = self.gi(r.randint(1, 3))
            return Chunk("shout(%s)" % s, lambda env, f=f: [fmt(f(env))])
        if k == "list":
            s, f = self.gl(r.randint(1, 3))
            return Chunk("shout(%s)" % s, lambda env, f=f: [fmt(f(env))])
        if k == "bool":
            s, f = self.gb(r.randint(1, 3))
            return Chunk("shout(%s)" % s, lambda env, f=f: [fmt(bool(f(env)))])
        if k == "interp":
            a, fa = self.gi(2)
            L, fl = self.gl(2)
            return Chunk('shout("n={%s} xs={%s} done")' % (a, L),
                         lambda env: ["n=%s xs=%s done" % (fmt(fa(env)), fmt(fl(env)))])
        L, fl = self.gl(2)
        which = r.choice(["first", "last"])
        pick = (lambda l: l[0] if l else None) if which == "first" else (lambda l: l[-1] if l else None)
        return Chunk("shout(%s.%s)" % (L, which), lambda env: [fmt(pick(fl(env)))])

    def let_int(self):
        s, f = self.gi(self.r.randint(1, 3))
        nm = self.fresh("n")
        mut = self.r.random() < 0.4
        kw = "brew" if mut else ":="
        src = ("brew %s = %s" % (nm, s)) if mut else ("%s := %s" % (nm, s))

        def run(env, nm=nm, f=f):
            env[nm] = f(env)
            return []
        c = Chunk(src, run)
        self._apply(c)
        (self.mut_ints if mut else self.ints).append(nm)
        if mut:
            self.ints.append(nm)
        return c

    def let_list(self):
        s, f = self.gl(self.r.randint(1, 3))
        nm = self.fresh("l")
        mut = self.r.random() < 0.5
        src = ("brew %s = %s" % (nm, s)) if mut else ("%s := %s" % (nm, s))

        def run(env, nm=nm, f=f):
            env[nm] = list(f(env))
            return []
        c = Chunk(src, run)
        self._apply(c)
        self.lists.append(nm)
        if mut:
            self.mut_lists.append(nm)
        return c

    def mutate(self):
        r = self.r
        if self.mut_ints and (not self.mut_lists or r.random() < 0.5):
            nm = r.choice(self.mut_ints)
            s, f = self.gi(r.randint(1, 2))
            op = r.choice(["=", "+=", "-="])
            ff = {"=": lambda a, b: b, "+=": ARITH["+"], "-=": ARITH["-"]}[op]

            def run(env):
                env[nm] = ff(env[nm], f(env))
                return []
            return Chunk("%s %s %s" % (nm, op, s), run)
        if not self.mut_lists:
            return None
        nm = r.choice(self.mut_lists)
        k = r.choice(["push", "push", "set", "setneg", "pop", "clear_push", "reassign"])
        cur = self.env[nm]
        if k == "push":
            s, f = self.gi(r.randint(0, 2))

            def run(env):
                env[nm] = env[nm] + [f(env)]
                return []
            return Chunk("%s.push(%s)" % (nm, s), run)
        if k in ("set", "setneg") and cur:
            s, f = self.gi(r.randint(0, 2))
            if k == "set":
                i = r.randrange(len(cur))
            else:
                i = -r.randint(1, len(cur))
            i0 = i

            def run(env):
                l = list(env[nm])
                if not (-len(l) <= i0 < len(l)):
                    raise Invalid("idx")
                l[i0] = f(env)
                env[nm] = l
                return []
            return Chunk("%s[%s] = %s" % (nm, litsrc(i0), s), run)
        if k == "pop":
            def run(env):
                l = list(env[nm])
                v = l.pop() if l else None
                env[nm] = l
                return [fmt(v)]
            return Chunk("shout(%s.pop())" % nm, run)
        if k == "clear_push":
            s, f = self.gi(1)

            def run(env):
                env[nm] = []
                env[nm] = [f(env)]
                return []
            return Chunk("%s.clear()\n%s.push(%s)" % (nm, nm, s), run)
        s, f = self.gl(2)

        def run(env):
            env[nm] = list(f(env))
            return []
        return Chunk("%s = %s" % (nm, s), run)

    def cow(self):
        """brew b = a; mutate b; neither may affect the other."""
        r = self.r
        if not self.lists:
            return None
        a = r.choice(self.lists)
        b = self.fresh("c")
        v, fv = self.gi(1)
        shape = r.choice(["push", "set", "both"])
        lines = []
        if a in self.mut_lists and shape in ("set", "both"):
            lines.append("brew %s = %s" % (b, a))
        else:
            lines.append("brew %s = %s" % (b, a))
        pre_a = shape == "both" and a in self.mut_lists

        def run(env):
            out = []
            bl = list(env[a])
            bl = bl + [fv(env)]
            out.append(fmt(env[a]))
            out.append(fmt(bl))
            if pre_a:
                al = list(env[a])
                if not al:
                    raise Invalid("empty")
                al[0] = 12345
                env[a] = al
                out.append(fmt(al))
                out.append(fmt(bl))
            return out
        lines.append("%s.push(%s)" % (b, v))
        lines.append("shout(%s)" % a)
        lines.append("shout(%s)" % b)
        if pre_a:
            lines.append("%s[0] = 12345" % a)
            lines.append("shout(%s)" % a)
            lines.append("shout(%s)" % b)
        return Chunk("\n".join(lines), run)

    def spell_chunk(self):
        r = self.r
        nm = self.fresh("f")
        if r.random() < 0.6:
            body, fb = self.gi(3, ("a", "b"), False, False)
            a1, f1 = self.gi(1)
            a2, f2 = self.gi(1)
            style = r.choice(["block", "arrow"])
            if style == "block":
                head = "spell %s(a: int, b: int) -> int {\n  %s\n}" % (nm, body)
            else:
                head = "spell %s(a: int, b: int) => %s" % (nm, body)
            src = head + "\nshout(%s(%s, %s))" % (nm, a1, a2)

            def run(env):
                return [fmt(fb({"a": f1(env), "b": f2(env)}))]
            return Chunk(src, run)
        if not self.lists:
            return None
        kk = r.randint(-5, 50)
        L, fl = self.gl(1)
        src = ("spell %s(ys: [int]) -> [int] {\n  brew zs = ys\n  zs.push(%s)\n  zs.push(len(ys))\n  zs\n}\n"
               "shout(%s(%s))\nshout(%s)" % (nm, litsrc(kk), nm, L, L))

        def run(env):
            l = fl(env)
            return [fmt(l + [kk, len(l)]), fmt(l)]
        return Chunk(src, run)

    def map_chunk(self):
        r = self.r
        nm = self.fresh("m")
        seed_key = r.choice(["seed", "zz"])
        if r.random() < 0.6:
            vocab = ["a", "b", "c", "d", "e"]
            words = [r.choice(vocab[:r.randint(2, 5)]) for _ in range(r.randint(1, 14))]
            lit = "[" + ", ".join('"%s"' % w for w in words) + "]"
            lines = ['brew %s = {"%s": 0}' % (nm, seed_key)]
            style = r.choice(["list", "words"])
            if style == "list":
                lines.append("chant w in %s {\n  %s[w] += 1\n}" % (lit, nm))
            else:
                lines.append('chant w in "%s".words {\n  %s[w] += 1\n}' % (" ".join(words), nm))
            lines += ["shout(%s)" % nm, "shout(%s.keys)" % nm, "shout(%s.values)" % nm,
                      'shout(%s["a"] ?? 0)' % nm, 'shout(%s["q"] ?? -1)' % nm, "shout(%s.len)" % nm]
            lines.append("%s[\"a\"] = 100\n%s[\"new\"] += 5\nshout(%s)" % (nm, nm, nm))

            def run(env):
                m = {seed_key: 0}
                for w in words:
                    m[w] = m.get(w, 0) + 1
                out = [fmt(m), fmt(list(m)), fmt(list(m.values())), fmt(m.get("a", 0)),
                       fmt(m.get("q", -1)), fmt(len(m))]
                m["a"] = 100
                m["new"] = m.get("new", 0) + 5
                out.append(fmt(m))
                return out
            return Chunk("\n".join(lines), run)
        if not self.lists:
            return None
        L, fl = self.gl(2)
        mod = r.randint(2, 5)
        lines = ["brew %s = {99: 0}" % nm,
                 "chant e in %s {\n  %s[e %% %d] += 1\n}" % (L, nm, mod),
                 "shout(%s)" % nm, "shout(%s.values.sum)" % nm]

        def run(env):
            m = {99: 0}
            for v in fl(env):
                k = crem(v, mod)
                m[k] = m.get(k, 0) + 1
            return [fmt(m), fmt(sum(m.values()))]
        return Chunk("\n".join(lines), run)

    def loop_chunk(self):
        r = self.r
        kind = r.choice(["while", "range", "list", "enum", "while"])
        acc = self.fresh("acc")
        init, finit = self.gi(1)
        lines = ["brew %s = %s" % (acc, init)]
        out = None
        out_init = None
        if r.random() < 0.3:
            out = self.fresh("out")
            out_init = [r.randint(0, 9), r.randint(0, 9)]
            lines.append("brew %s = [%d, %d]" % (out, out_init[0], out_init[1]))
        if kind == "list":
            L, fl = self.gl(2)
            return self._loop_list_fix(acc, init, finit, out, out_init, L, fl)
        ctr = "i" if kind != "while" else self.fresh("w")
        loc = (acc, ctr) if kind != "enum" else (acc, "i", "e")
        steps = []  # (src, fn(env) -> None | 'skip' | 'bail')
        bailsafe = True
        for _ in range(r.randint(1, 3)):
            t = r.choice(["add", "sub", "set", "if", "if", "skip", "bail", "push"])
            if t == "push" and out is None:
                t = "add"
            if t in ("add", "sub", "set"):
                s, f = self.gi(2, loc)
                if t == "add":
                    steps.append(("%s += %s" % (acc, s),
                                  lambda e, f=f: e.__setitem__(acc, wrap(e[acc] + f(e)))))
                elif t == "sub":
                    steps.append(("%s -= %s" % (acc, s),
                                  lambda e, f=f: e.__setitem__(acc, wrap(e[acc] - f(e)))))
                else:
                    steps.append(("%s = %s" % (acc, s),
                                  lambda e, f=f: e.__setitem__(acc, f(e))))
            elif t == "push":
                s, f = self.gi(1, loc)
                steps.append(("%s.push(%s)" % (out, s),
                              lambda e, f=f: e.__setitem__(out, e[out] + [f(e)])))
            elif t == "if":
                c, fc = self.gb(1, loc)
                a, fa = self.gi(1, loc)
                b, fb = self.gi(1, loc)
                steps.append(("perhaps %s {\n    %s += %s\n  } otherwise {\n    %s -= %s\n  }" % (c, acc, a, acc, b),
                              lambda e, fc=fc, fa=fa, fb=fb: e.__setitem__(
                                  acc, wrap(e[acc] + fa(e)) if fc(e) else wrap(e[acc] - fb(e)))))
            elif t == "skip":
                c, fc = self.gb(1, loc)
                steps.append(("perhaps %s {\n    skip\n  }" % c, lambda e, fc=fc: "skip" if fc(e) else None))
            else:
                c, fc = self.gb(1, loc)
                steps.append(("perhaps %s {\n    bail\n  }" % c, lambda e, fc=fc: "bail" if fc(e) else None))
        body = "\n".join("  " + s for s, _ in steps)
        fns = [f for _, f in steps]
        if kind == "while":
            n = r.randint(1, 8)
            lines.append("brew %s = 0" % ctr)
            lines.append("spin %s < %d {\n  %s += 1\n%s\n}" % (ctr, n, ctr, body))
        elif kind == "range":
            a = r.randint(-3, 3)
            b = a + r.randint(0, 8)
            incl = r.random() < 0.5
            lines.append("chant i in %d..%s%d {\n%s\n}" % (a, "=" if incl else "", b, body))
        else:
            L, fl = self.gl(2)
            if re.match(r"^\(-?\d+\.\.=?-?\d+\)$", L):
                # enumerating a bare range literal is a deliberate compile error
                L, fl = "sort(%s)" % L, (lambda e, fl=fl: sorted(fl(e)))
            lines.append("chant i, e in %s {\n%s\n}" % (L, body))
        lines.append("shout(%s)" % acc)
        if out:
            lines.append("shout(%s)" % out)
        src = "\n".join(lines)

        def run(env):
            e = dict(env)
            e[acc] = finit(env)
            if out:
                e[out] = list(out_init)

            def body_once():
                for fn in fns:
                    res = fn(e)
                    if res:
                        return res
                return None
            if kind == "while":
                e[ctr] = 0
                while e[ctr] < n:
                    e[ctr] += 1
                    if body_once() == "bail":
                        break
            elif kind == "range":
                rng = range(a, b + 1 if incl else b)
                for i in rng:
                    e["i"] = i
                    if body_once() == "bail":
                        break
            else:
                for i, v in enumerate(fl(env)):
                    e["i"], e["e"] = i, v
                    if body_once() == "bail":
                        break
            env[acc] = e[acc]
            res = [fmt(e[acc])]
            if out:
                env[out] = e[out]
                res.append(fmt(e[out]))
            return res
        c = Chunk(src, run)
        return c

    def _loop_list_fix(self, acc, init, finit, out, out_init, L, fl):
        """Loop over a list with variable e."""
        r = self.r
        loc = (acc, "e")
        steps = []
        for _ in range(r.randint(1, 3)):
            t = r.choice(["add", "sub", "set", "if", "skip", "bail", "push"])
            if t == "push" and out is None:
                t = "add"
            if t in ("add", "sub", "set"):
                s, f = self.gi(2, loc)
                if t == "add":
                    steps.append(("%s += %s" % (acc, s),
                                  lambda e, f=f: e.__setitem__(acc, wrap(e[acc] + f(e)))))
                elif t == "sub":
                    steps.append(("%s -= %s" % (acc, s),
                                  lambda e, f=f: e.__setitem__(acc, wrap(e[acc] - f(e)))))
                else:
                    steps.append(("%s = %s" % (acc, s),
                                  lambda e, f=f: e.__setitem__(acc, f(e))))
            elif t == "push":
                s, f = self.gi(1, loc)
                steps.append(("%s.push(%s)" % (out, s),
                              lambda e, f=f: e.__setitem__(out, e[out] + [f(e)])))
            elif t == "if":
                c, fc = self.gb(1, loc)
                a, fa = self.gi(1, loc)
                b, fb = self.gi(1, loc)
                steps.append(("perhaps %s {\n    %s += %s\n  } otherwise {\n    %s -= %s\n  }" % (c, acc, a, acc, b),
                              lambda e, fc=fc, fa=fa, fb=fb: e.__setitem__(
                                  acc, wrap(e[acc] + fa(e)) if fc(e) else wrap(e[acc] - fb(e)))))
            elif t == "skip":
                c, fc = self.gb(1, loc)
                steps.append(("perhaps %s {\n    skip\n  }" % c, lambda e, fc=fc: "skip" if fc(e) else None))
            else:
                c, fc = self.gb(1, loc)
                steps.append(("perhaps %s {\n    bail\n  }" % c, lambda e, fc=fc: "bail" if fc(e) else None))
        body = "\n".join("  " + s for s, _ in steps)
        lines = ["brew %s = %s" % (acc, init)]
        if out:
            lines.append("brew %s = [%d, %d]" % (out, out_init[0], out_init[1]))
        lines.append("chant e in %s {\n%s\n}" % (L, body))
        lines.append("shout(%s)" % acc)
        if out:
            lines.append("shout(%s)" % out)
        fns = [f for _, f in steps]

        def run(env):
            e = dict(env)
            e[acc] = finit(env)
            if out:
                e[out] = list(out_init)
            for v in fl(env):
                e["e"] = v
                stop = False
                for fn in fns:
                    res = fn(e)
                    if res == "bail":
                        stop = True
                        break
                    if res == "skip":
                        break
                if stop:
                    break
            env[acc] = e[acc]
            res = [fmt(e[acc])]
            if out:
                env[out] = e[out]
                res.append(fmt(e[out]))
            return res
        return Chunk("\n".join(lines), run)

    # ---- driver
    def _apply(self, c):
        """Run a chunk against the live env (used while generating)."""
        c.run(self.env)

    def program(self):
        r = self.r
        chunks = []
        # seed with a few bindings so later chunks have material
        for _ in range(r.randint(2, 4)):
            chunks.append(self._retry(self.let_int if r.random() < 0.5 else self.let_list))
        if not self.lists:
            chunks.append(self._retry(self.let_list))
        for _ in range(r.randint(8, 16)):
            k = r.choice(["show", "show", "show", "let_int", "let_list", "mutate", "mutate",
                          "cow", "spell", "map", "loop", "loop"])
            c = None
            for _try in range(5):
                try:
                    if k == "show":
                        c = self.show()
                    elif k == "let_int":
                        c = self.let_int()
                    elif k == "let_list":
                        c = self.let_list()
                    elif k == "mutate":
                        c = self.mutate()
                    elif k == "cow":
                        c = self.cow()
                    elif k == "spell":
                        c = self.spell_chunk()
                    elif k == "map":
                        c = self.map_chunk()
                    else:
                        c = self.loop_chunk()
                    if c is None:
                        break
                    if k not in ("let_int", "let_list"):
                        # dry run against a copy so Invalid chunks are discarded
                        trial = dict(self.env)
                        c.run(trial)
                        self.env.clear()
                        self.env.update(trial)
                    break
                except Invalid:
                    c = None
                    k = "show"
                except (KeyError, IndexError, ZeroDivisionError):
                    c = None
                    k = "show"
            if c is None:
                continue
            # loop chunks register their accumulators as readable ints
            chunks.append(c)
            self._register(c)
        # final dump of mutable state
        for nm in self.mut_ints:
            chunks.append(Chunk("shout(%s)" % nm, lambda env, nm=nm: [fmt(env[nm])]))
        for nm in self.mut_lists:
            chunks.append(Chunk("shout(%s)" % nm, lambda env, nm=nm: [fmt(env[nm])]))
        return chunks

    def _retry(self, fn):
        while True:
            try:
                return fn()
            except Invalid:
                pass

    def _register(self, c):
        # names defined by chunk text: acc/out/c vars are not reused except accs
        for line in c.src.split("\n"):
            if line.startswith("brew acc"):
                nm = line.split()[1]
                if nm not in self.ints:
                    self.ints.append(nm)
            elif line.startswith("brew out"):
                nm = line.split()[1]
                if nm not in self.lists:
                    self.lists.append(nm)


def build(seed):
    rng = random.Random(seed)
    g = Gen(rng)
    return g.program()


def simulate(chunks):
    env = {}
    out = []
    for c in chunks:
        out += c.run(env)
    return "".join(l + "\n" for l in out)


def render(chunks):
    return "# fuzz program\n" + "\n".join(c.src for c in chunks) + "\n"


# ---------------------------------------------------------------- execution
def run_aryan(aryan, path, safe, timeout=120):
    cmd = [aryan, "run"] + (["--safe"] if safe else []) + [path]
    env = dict(os.environ, NO_COLOR="1")
    try:
        p = subprocess.run(cmd, capture_output=True, text=True, env=env, timeout=timeout)
    except subprocess.TimeoutExpired:
        return "timeout", "", "timeout"
    if p.returncode != 0:
        kind = "compile-error" if "skill issue" in p.stderr and "-->" in p.stderr else "crash"
        return kind, p.stdout, p.stderr
    return "ok", p.stdout, p.stderr


def check_source(aryan, src, expected, safe, tmpdir, tag):
    path = os.path.join(tmpdir, tag + ".aryan")
    with open(path, "w") as f:
        f.write(src)
    kind, out, err = run_aryan(aryan, path, safe)
    if kind != "ok":
        return kind, out, err
    if out != expected:
        return "mismatch", out, err
    return None, out, err


def reduce_chunks(chunks, aryan, safe, tmpdir, tag, kind):
    """Delete chunks one at a time while the program still fails."""
    cur = list(chunks)
    changed = True
    while changed:
        changed = False
        i = 0
        while i < len(cur):
            cand = cur[:i] + cur[i + 1:]
            try:
                exp = simulate(cand)
            except (Invalid, KeyError, IndexError, ZeroDivisionError):
                i += 1
                continue
            if not cand:
                i += 1
                continue
            res, _, _ = check_source(aryan, render(cand), exp, safe, tmpdir, tag + "_red")
            if res == kind:
                cur = cand
                changed = True
            else:
                i += 1
    return cur


def one(args, idx, tmpdir):
    seed = args.seed * 1000003 + idx
    chunks = build(seed)
    expected = simulate(chunks)
    src = render(chunks)
    tag = "s%d_i%d" % (args.seed, idx)
    res, out, err = check_source(args.aryan, src, expected, args.safe, tmpdir, tag)
    return idx, tag, chunks, src, expected, res, out, err


def main():
    ap = argparse.ArgumentParser(description="Differential fuzzer for the Aryan compiler")
    ap.add_argument("--iters", type=int, default=100)
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--aryan", default=os.path.join(ROOT, "target", "release", "aryan"))
    ap.add_argument("--safe", action="store_true", help="pass --safe to aryan run")
    ap.add_argument("--keep", action="store_true", help="save every generated program")
    ap.add_argument("--jobs", type=int, default=4)
    ap.add_argument("--no-reduce", action="store_true")
    ap.add_argument("--start", type=int, default=0, help="first iteration index")
    ap.add_argument("--print", dest="print_only", type=int, default=None,
                    help="print program for iteration N and its expected output, then exit")
    args = ap.parse_args()
    fails_dir = os.path.join(HERE, "failures")
    os.makedirs(fails_dir, exist_ok=True)
    gi = os.path.join(fails_dir, ".gitignore")
    if not os.path.exists(gi):
        with open(gi, "w") as f:
            f.write("*\n!.gitignore\n")

    if args.print_only is not None:
        ch = build(args.seed * 1000003 + args.print_only)
        sys.stdout.write(render(ch))
        sys.stdout.write("# ---- expected\n")
        sys.stdout.write("".join("# " + l + "\n" for l in simulate(ch).splitlines()))
        return 0

    if not os.path.exists(args.aryan):
        print("aryan binary not found at %s (run cargo build --release)" % args.aryan)
        return 2

    failures = 0
    with tempfile.TemporaryDirectory() as tmpdir:
        with ThreadPoolExecutor(max_workers=max(1, args.jobs)) as ex:
            futs = [ex.submit(one, args, i, tmpdir) for i in range(args.start, args.start + args.iters)]
            for fut in futs:
                idx, tag, chunks, src, expected, res, out, err = fut.result()
                if args.keep:
                    with open(os.path.join(fails_dir, tag + ".aryan"), "w") as f:
                        f.write(src)
                if res is None:
                    continue
                failures += 1
                base = os.path.join(fails_dir, tag)
                with open(base + ".aryan", "w") as f:
                    f.write(src)
                with open(base + ".expected", "w") as f:
                    f.write(expected)
                with open(base + ".actual", "w") as f:
                    f.write(out + ("\n--- stderr ---\n" + err if err else ""))
                print("FAIL [%s] %s -> %s.aryan" % (res, tag, base))
                if res == "mismatch":
                    el, al = expected.splitlines(), out.splitlines()
                    for n in range(max(len(el), len(al))):
                        e = el[n] if n < len(el) else "<missing>"
                        a = al[n] if n < len(al) else "<missing>"
                        if e != a:
                            print("  first diff at output line %d:\n    expected: %s\n    actual:   %s" % (n + 1, e, a))
                            break
                else:
                    print("  " + (err.strip().splitlines() or [""])[0][:200])
                if not args.no_reduce:
                    small = reduce_chunks(chunks, args.aryan, args.safe, tmpdir, tag, res)
                    msrc = render(small)
                    with open(base + ".min.aryanan", "w") as f:
                        f.write(msrc)
                    with open(base + ".min.expected", "w") as f:
                        f.write(simulate(small))
                    print("  reduced to %d of %d statements -> %s.min.aryanan" % (len(small), len(chunks), base))
    print("%d programs, %d failures (seed %d)" % (args.iters, failures, args.seed))
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
