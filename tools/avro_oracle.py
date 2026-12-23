"""Runs Avro's own spelling rules, to compare our engine with them.

Translates clsEnglishToBangla.pas (Pascal, MPL 2.0) into Python in memory.
Usage: python tools/avro_oracle.py <Avro "Keyboard and Spell checker" folder> < words > results
Each output line is: typed <TAB> what Avro produces.
"""
import re, sys

TOK = re.compile(r"""\s+|//[^\n]*|\{.*?\}|\(\*.*?\*\)|(?P<s>(?:'(?:[^'\n]|'')*'|\#\$?[0-9A-Fa-f]+)+)|(?P<n>\$[0-9A-Fa-f]+|\d+)|(?P<i>[A-Za-z_]\w*)|(?P<o>:=|<>|<=|>=|\.\.|[-+*/=<>()\[\],;:.@^])""", re.S)

def lex(src):
    out, p = [], 0
    while p < len(src):
        m = TOK.match(src, p)
        if not m: raise SyntaxError(src[p:p + 40])
        p = m.end()
        if m["s"]:
            text = ""
            for q, c in re.findall(r"'((?:[^'\n]|'')*)'|\#(\$?[0-9A-Fa-f]+)", m["s"]):
                text += chr(int(c.replace("$", "0x"), 0)) if c else q.replace("''", "'")
            out.append(("s", text))
        elif m["n"]: out.append(("n", int(m["n"].replace("$", "0x"), 0)))
        elif m["i"]: out.append(("i", m["i"].lower()))
        elif m["o"]: out.append(("o", m["o"]))
    return out + [("end", "")]

class Compiler:
    def __init__(self, toks, start, methods):
        self.t, self.p, self.methods, self.lines, self.tmp = toks, start, methods, [], 0
    def peek(self, v=None): return self.t[self.p][1] if v is None else (self.t[self.p][0] in "io" and self.t[self.p][1] == v)
    def take(self, v=None):
        k, x = self.t[self.p]
        if v is not None and not (k in "io" and x == v): raise SyntaxError(f"want {v}, got {x} near {self.t[self.p-8:self.p+4]}")
        self.p += 1
        return x
    def emit(self, d, s): self.lines.append("    " * d + s)

    def routine(self):
        self.take(); self.take(); self.take("."); self.name = self.take()
        self.locals, params = set(), []
        if self.peek("("):
            self.take()
            while not self.peek(")"):
                names = []
                while not self.peek(":"):
                    x = self.take()
                    if x not in ("const", "var", ","): names.append(x)
                self.take(":"); self.take(); params += names
                if self.peek(";"): self.take()
            self.take(")")
        if self.peek(":"): self.take(); self.take()
        self.take(";"); self.locals |= set(params)
        if self.peek("var"):
            self.take()
            while not self.peek("begin"):
                names = []
                while not self.peek(":"):
                    x = self.take()
                    if x != ",": names.append(x)
                self.take(":"); self.take(); self.take(";"); self.locals |= set(names)
        self.emit(1, f"def m_{self.name}(self{''.join(', v_' + x for x in params)}):")
        for v in sorted(self.locals - set(params)) : self.emit(2, f"v_{v} = ''")
        self.emit(2, "result = ''"); self.block(2); self.emit(2, "return result")

    def block(self, d):
        self.take("begin"); self.emit(d, "pass")
        while not self.peek("end"): self.stmt(d)
        self.take("end")

    def body(self, d): self.emit(d, "pass"); self.stmt(d, inner=True)

    def stmt(self, d, inner=False):
        if self.peek(";"):
            if not inner: self.take()
            return
        if self.peek("begin"): return self.block(d)
        if self.peek("if"):
            self.take(); c = self.expr(); self.take("then"); self.emit(d, f"if {c}:"); self.body(d + 1)
            if self.peek("else"): self.take(); self.emit(d, "else:"); self.body(d + 1)
            return
        if self.peek("for"):
            self.take(); v = self.take(); self.take(":="); a = self.expr(); self.take("to"); b = self.expr(); self.take("do")
            self.emit(d, f"for v_{v} in range({a}, ({b}) + 1):"); return self.body(d + 1)
        if self.peek("repeat"):
            self.take(); self.emit(d, "while True:"); self.emit(d + 1, "pass")
            while not self.peek("until"): self.stmt(d + 1)
            self.take(); self.emit(d + 1, f"if {self.expr()}: break"); return
        if self.peek("case"):
            self.take(); self.tmp += 1; c = f"c{self.tmp}"; self.emit(d, f"{c} = {self.expr()}"); self.take("of"); word = "if"
            while not self.peek("end"):
                if self.peek("else"):
                    self.take(); self.emit(d, "else:"); self.emit(d + 1, "pass")
                    while not self.peek("end"): self.stmt(d + 1)
                    break
                tests = []
                while True:
                    a = self.add()
                    if self.peek(".."): self.take(); tests.append(f"{a} <= {c} <= {self.add()}")
                    else: tests.append(f"{c} == {a}")
                    if self.peek(","): self.take(); continue
                    break
                self.take(":"); self.emit(d, f"{word} {' or '.join(tests)}:"); word = "elif"; self.body(d + 1)
                if self.peek(";"): self.take()
            self.take("end"); return
        if self.peek("exit"): self.take(); return self.emit(d, "return result")
        if self.peek("break"): self.take(); return self.emit(d, "break")
        if self.peek("inc"): 
            self.take(); self.take("("); v = self.factor(); self.take(")"); return self.emit(d, f"{v} += 1")
        name = self.take()
        if self.peek(":="):
            self.take(); e = self.expr()
            target = "result" if name in ("result", self.name) else f"v_{name}" if name in self.locals else f"self.f_{name}"
            return self.emit(d, f"{target} = {e}")
        self.p -= 1; self.emit(d, self.factor())

    def expr(self):
        a = self.add()
        while self.t[self.p][0] == "o" and self.peek() in ("=", "<>", "<", ">", "<=", ">="):
            op = {"=": "==", "<>": "!="}.get(self.peek(), self.peek()); self.take(); a = f"({a} {op} {self.add()})"
        return a
    def add(self):
        a = self.mul()
        while (self.t[self.p][0] == "o" and self.peek() in "+-") or self.peek("or"):
            op = self.take(); a = f"({a} {op} {self.mul()})"
        return a
    def mul(self):
        a = self.factor()
        while self.peek("*") or self.peek("and"): op = self.take(); a = f"({a} {op} {self.factor()})"
        return a
    def factor(self):
        k, x = self.t[self.p]; self.p += 1
        if k in "sn" : return repr(x)
        if x == "(": a = self.expr(); self.take(")"); return f"({a})"
        if x == "not": return f"(not {self.factor()})"
        if x == "-": return f"(-{self.factor()})"
        if x in ("true", "false"): return x.capitalize()
        args = None
        if self.peek("("):
            self.take(); args = []
            while not self.peek(")"):
                args.append(self.expr())
                if self.peek(","): self.take()
            self.take(")")
        if x in ("result", self.name) and args is None: r = "result"
        elif x in self.locals: r = f"v_{x}"
        elif x in self.methods: r = f"self.m_{x}({', '.join(args or [])})"
        elif args is not None: r = f"{x}({', '.join(args)})"
        else: r = f"self.f_{x}"
        if self.peek("["): self.take(); i = self.expr(); self.take("]"); r = f"at({r}, {i})"
        return r

def load(folder):
    read = lambda f: open(f"{folder}/{f}", encoding="utf-8-sig", errors="replace").read()
    chars = {n.lower(): chr(int(v, 16)) for n, v in re.findall(r"^\s*(\w+):\s*Char\s*=\s*#\$([0-9A-Fa-f]+)", read("Units/BanglaChars.pas"), re.M)}
    toks = lex(read("Classes/clsEnglishToBangla.pas").split("implementation", 1)[1])
    starts = [i for i in range(len(toks) - 3) if toks[i][1] in ("procedure", "function") and toks[i][0] == "i" and toks[i + 2][1] == "."]
    methods = {toks[i + 3][1] for i in starts}
    code = ["class Avro:"]
    for i in starts:
        if toks[i + 3][1] in ("cuttext", "convert"): continue  # only needed for autocorrect
        c = Compiler(toks, i, methods); c.routine(); code += c.lines
    env = {"at": lambda s, i: s[i - 1:i], "midstr": lambda s, p, n: s[max(p, 1) - 1:max(p, 1) - 1 + max(n, 0)], "leftstr": lambda s, n: s[:max(n, 0)],
           "length": len, "lowercase": lambda s: s.lower(), "ord": ord, "ansiendsstr": lambda a, b: b.endswith(a)}
    exec("\n".join(code), env)
    avro = env["Avro"]()
    for n, v in chars.items(): setattr(avro, "f_" + n, v)
    avro.f_enablejonukta = "NO"; avro.f_autocorrect = False; avro.f_determinezwnj_zwj = "\u200d"
    def convert(text):
        avro.f_penglishtext = avro.m_correctcase(text)
        return avro.m_myconvert()
    return convert

if __name__ == "__main__":
    convert = load(sys.argv[1])
    sys.stdout.reconfigure(encoding="utf-8", newline="\n")
    for line in sys.stdin:
        w = line.rstrip("\r\n")
        print(f"{w}\t{convert(w)}")
