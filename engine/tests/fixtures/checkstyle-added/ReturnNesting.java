class ReturnNesting {
  boolean f(boolean c) {
    if (c) { } else { }
    if (c) return true; else return (false);
    if (c) return true; else return c;
    if (c) return true; else ;
    if (c) return true; else throw x;
    if (c) return true; else return !true;
    if (c) return true; else return false == c;
    if (c) return true; else return true ? a : b;
    if (c) { return true; } else { x(); return false; }
    if (c) { return true; } else { return /* a */ false; }
    if (c) for (;;) return true; else return false;
    if (c) if (d) return true; else return false; else return true;
    for (;;) if (c) return true; else return false;
    r = () -> { if (c) return true; else return false; };
    if (c) { return true; x(); } else { return false; x(); }
    switch (a) { case 1: if (c) return true; else return false; }
    if (c) /* a */ return true; /* b */ else /* c */ return false;
  }
}
