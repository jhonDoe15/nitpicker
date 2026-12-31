class Returns {
  boolean f(boolean c, int i) {
    if (c) { return true; } else { return false; }
    if (c) return true; else return false;
    if (c) return false; else return true;
    if (c) return true; else return true;
    if (c) { return true; }
    if (c) return true;
    return false;
  }
  boolean g(boolean c) {
    if (c) { return true; } else return false;
    if (c) return true; else { return false; }
    if (c) { return (true); } else { return false; }
    if (c) { ; return true; } else { return false; }
    if (c) { return true; } else { return false; /* x */ }
    if (c) { /* y */ return true; } else { return false; }
    if (c) { { return true; } } else { return false; }
    if (c) { return true; } else if (c) { return false; } else { return true; }
    if (c) { return c; } else { return false; }
    if (c) { return !true; } else { return false; }
    if (c) { return; } else { return; }
    if (c) { } else { return true; }
    if (c)
      return
        true;
    else
      return false;
    if (c) { return true; };
    if (c) return Boolean.TRUE; else return Boolean.FALSE;
    x: if (c) return true; else return false;
    if (c) { return true; // z
    } else { return false; }
    if (c) { return true; ; } else { return false; }
    if (c) {{ return true; }} else return false;
    if (c) return true; // a
    else return false;
    return true;
  }
}
