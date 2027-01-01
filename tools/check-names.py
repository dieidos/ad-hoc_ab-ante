#!/usr/bin/env python3
"""Do the names the guards use exist, including on branches never taken?

⛔ THE FAULT THIS CLAUSE CLOSES (A157). A fix wrote `BS + "b"` into the produced file: `BS` was a
variable OF THE FIX SCRIPT, not of the file. The result compiled — it is valid Python — and passed
every green run. It burst only on the first run where the guard had something to say: the alarm
branch.

    A guard is played, in normal running, only on its silent path. Its faults therefore live exactly
    where nobody looks: in what it would say if it had to speak.

⛳ WHY NOT A WITNESS. A witness per branch would guard the branches I thought of — and that is
precisely the guard shape A155 sets aside. This clause knows no branch: it reads the program's tree
and asks of EVERY loaded name whether it can resolve. It depends neither on the number of branches,
nor on their shape, nor on my memory of having played them.

⚠ What it does NOT do: it does not follow nested scopes finely, knows neither `globals()` nor
conditional imports. It is therefore CAUTIOUS — it cries only over a name that no visible scope
introduces. A guard that cries falsely gets silenced; this one prefers silence on doubt and speech
on certainty.

⛳ It reads ITSELF: the file is in its own walk, failing which the instrument guarding the guards
would be the only one unguarded.
"""
import ast
import builtins
import glob
import os
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
KNOWN = set(dir(builtins)) | {"__file__", "__name__", "__doc__", "__builtins__"}


class Scope(ast.NodeVisitor):
    """Collects the names INTRODUCED by a body: assignments, loops, `with`, `except`, defs."""

    def __init__(self):
        self.bound = set()

    def bind(self, target):
        if isinstance(target, ast.Name):
            self.bound.add(target.id)
        elif isinstance(target, (ast.Tuple, ast.List)):
            for e in target.elts:
                self.bind(e)
        elif isinstance(target, ast.Starred):
            self.bind(target.value)

    def visit_Assign(self, n):
        for t in n.targets:
            self.bind(t)
        self.generic_visit(n)

    def visit_AugAssign(self, n):
        self.bind(n.target)
        self.generic_visit(n)

    def visit_AnnAssign(self, n):
        self.bind(n.target)
        self.generic_visit(n)

    def visit_NamedExpr(self, n):
        self.bind(n.target)
        self.generic_visit(n)

    def visit_For(self, n):
        self.bind(n.target)
        self.generic_visit(n)

    def visit_comprehension(self, n):
        self.bind(n.target)
        self.generic_visit(n)

    def visit_With(self, n):
        for it in n.items:
            if it.optional_vars is not None:
                self.bind(it.optional_vars)
        self.generic_visit(n)

    def visit_ExceptHandler(self, n):
        if n.name:
            self.bound.add(n.name)
        self.generic_visit(n)

    def visit_Import(self, n):
        for a in n.names:
            self.bound.add((a.asname or a.name).split(".")[0])

    def visit_ImportFrom(self, n):
        for a in n.names:
            self.bound.add(a.asname or a.name)

    def visit_FunctionDef(self, n):
        self.bound.add(n.name)

    def visit_AsyncFunctionDef(self, n):
        self.bound.add(n.name)

    def visit_ClassDef(self, n):
        self.bound.add(n.name)

    def visit_Global(self, n):
        self.bound.update(n.names)

    def visit_Nonlocal(self, n):
        self.bound.update(n.names)

    def visit_Lambda(self, n):
        pass  # its scope is handled apart


def introduced(node):
    """Names bound by `node`'s body, without entering the nested functions."""
    s = Scope()
    for child in ast.iter_child_nodes(node):
        if isinstance(child, (ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef)):
            s.bound.add(child.name)
            continue
        s.visit(child)
    return s.bound


def arguments(f):
    a = f.args
    n = set()
    for group in (a.posonlyargs, a.args, a.kwonlyargs):
        n.update(x.arg for x in group)
    if a.vararg:
        n.add(a.vararg.arg)
    if a.kwarg:
        n.add(a.kwarg.arg)
    return n


def orphans(path):
    """Does every LOADED name resolve in a visible scope?"""
    tree = ast.parse(open(path, encoding="utf-8").read(), path)
    at_module = introduced(tree) | KNOWN
    found = []
    examined = [0]

    def walk(node, visible):
        for child in ast.iter_child_nodes(node):
            if isinstance(child, (ast.FunctionDef, ast.AsyncFunctionDef)):
                inside = visible | arguments(child) | introduced(child)
                for c in ast.iter_child_nodes(child):
                    walk_body(c, inside)
            elif isinstance(child, ast.ClassDef):
                walk(child, visible | introduced(child))
            else:
                walk_body(child, visible)

    def walk_body(node, visible):
        if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef)):
            walk(ast.Module(body=[node], type_ignores=[]), visible)
            return
        if isinstance(node, ast.Lambda):
            inside = visible | arguments(node)
            walk_body(node.body, inside)
            return
        if isinstance(node, ast.Name) and isinstance(node.ctx, ast.Load):
            examined[0] += 1
            if node.id not in visible:
                found.append((node.lineno, node.id))
            return
        for e in ast.iter_child_nodes(node):
            walk_body(e, visible)

    walk(tree, at_module)

    # ⛔ REQUIREMENT ①, held by a SECOND METHOD. `walk` is a HAND-WRITTEN traversal: if it has a
    #    hole — a node kind I did not think of — it visits less, finds nothing, and returns the same
    #    green as a sound file.
    #
    #    `ast.walk` is exhaustive and shares not one line with it. The two counts MUST coincide; the
    #    gap designates a hole in mine, never in its.
    #
    #        A guard that does not know how much it looked at does not know whether it looked.
    expected = sum(1 for n in ast.walk(tree)
                   if isinstance(n, ast.Name) and isinstance(n.ctx, ast.Load))
    return found, examined[0], expected


def main():
    files = sorted(glob.glob(os.path.join(ROOT, "tools", "*.py")))
    if not files:
        print("[GUARD IN DEFAULT] no Python file walked: this clause guards nothing.")
        return 1
    if os.path.abspath(__file__) not in [os.path.abspath(f) for f in files]:
        print("[GUARD IN DEFAULT] this clause does not read itself.")
        return 1

    fault = 0
    total = 0
    for f in files:
        found, examined, expected = orphans(f)
        rel = os.path.relpath(f, ROOT).replace(chr(92), "/")
        if examined != expected:
            print("[GUARD IN DEFAULT] %s: my walk saw %d loaded names, `ast.walk` counts %d."
                  % (rel, examined, expected))
            print("  The gap is a HOLE IN MY WALK - a node kind I do not traverse.")
            print("  Everything living behind that hole was never looked at, and my green covered it.")
            return 1
        for line, name in found:
            print("[REFUSED] %s:%d  name not found: %s" % (rel, line, name))
            fault = 1
        total += 1
    if fault:
        print("  A name that exists in no visible scope will only fail on the run where the guard")
        print("  has something to say - that is, never while anyone is watching it.")
        return 1
    print("names: clean - %d Python file(s), no loaded name without a scope" % total)
    return 0


if __name__ == "__main__":
    sys.exit(main())
