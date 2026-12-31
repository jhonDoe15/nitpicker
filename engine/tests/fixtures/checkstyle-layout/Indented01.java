class Indented01 {
    void m0() {
        X x = {
  {1,
  2
  },
  {
  1,
  {
  {
  2
  }
  }
  }
        };
    }
    void m1() {
        X x = { {1,
      2
      },
      {
      {
      2
      }
      }
        };
    }
    void m2() {
        X x =
        {
        {1,
        2
        }
        };
    }
    void m3() {
    foo(new A[] {
         {1,
         2
         }
    });
    }
    void m4() {
    foo(
        new A[]
            {1,
            2
            }
    );
    }
    void m5() {
    a[
                new B()] = 1;
    }
    void m6() {
    a[1][
    new B()] = 1;
    }
    void m7() {
    x = a[
          new B()];
    }
    void m8() {
    a[
new B()].b();
    }
    void m9() {
    a[
  new B()].c = 1;
    }
    void m10() {
    a[
      new B()]++;
    }
    void m11() {
    x = b + a[
        new B()];
    }
    void m12() {
    a[b ?
         new B() : 1] = 1;
    }
    void m13() {
    do {
    } while (!a.b(c[i])
            || (c[i] >= d
            && c[i] <= e));
    }
    void m14() {
    do {
    } while (a
                || (c[i] >= d
                && c[i] <= e));
    }
    void m15() {
    while (!a.b(c[i])
    || (c[i] >= d
    && c[i] <= e)) {}
    }
    void m16() {
    x =
        new A(
          c,
          d,
          new B(2));
    }
    void m17() {
    x =
        new A(
new B(2),
c,
new B(2));
    }
    void m18() {
    x =
        new A(
  new B(2).c(),
  c,
  new B(2));
    }
    void m19() {
    x =
        new A(
      b.c(),
      c,
      new B(2));
    }
    void m20() {
    x =
        new A(
        new int[2],
        c);
    }
    void m21() {
    x =
        new A(
         (new B()),
         c);
    }
    void m22() {
    x =
        new A(c,
            new B(2),
            c);
    }
    void m23() {
    a(b(new A() {{
                put(1);
                x = 2;
                }}));
    }
    void m24() {
    x = new A() {{
    put(1);
    }};
    }
    void m25() {
    x =
        new A() {{
          put(1);
          }};
    }
    void m26() {
    a.b()
        .c(new A() {{
put(1);
}
});
    }
    void m27() {
    x = new A() { int x; {
  put(1);
  }
    };
    }
    void m28() {
    x = new A() {
    int y; {
      put(1);
      }
    };
    }
    void m29() {
    x = new A() { static {
        put(1);
        }
    };
    }
    void m30() {
    x = new A() { int y;
         int z; };
    }
    void m31() {
    x = new A() { int y;
            int z; int w; };
    }
    void m32() {
    x = new A() { 
                int z; }.b();
    }
    void m33() {
    x = new A() { 
    int z;
    }.b();
    }
    void m34() {
    x = new A() {
          void a() {
          }};
    }
    void m35() {
    x = new A() { void a() {
b();
}};
    }
    void m36() {
    x = new A() { void a() {
  b();
  }
  };
    }
    void m37() {
    x = new A() { {
      b();
      }
      };
    }
    void m38() {
    x = new A() { { b();
        c(); } };
    }
    void m39() {
    x =
        new A(
         (b),
         c);
    }
    void m40() {
    x =
        new A(
            (b) + 1,
            c);
    }
    void m41() {
    x =
        new A(
                (B) b,
                c);
    }
    void m42() {
    x =
        new A(
    new B() + 1,
    c);
    }
    void m43() {
    x =
        new A(
          new B().d,
          c);
    }
    void m44() {
    x =
        new A(
x -> 1,
c);
    }
    void m45() {
    x =
        new A(
  !b,
  c);
    }
    void m46() {
    x =
        new A(
      switch (b) { default -> 1; },
      c);
    }
    void m47() {
    try (X x =
        new A(new B()) {
        @O
        public void a() { b();
        }
        }) {}
    }
    void m48() {
    try (X x =
         new A(new B(),
         c,
         new D())) {}
    }
    void m49() {
    try (X x =
        new A(
            c,
            new D())) {}
    }
    void m50() {
    try (X x = new A(new B()) {
                @O
                public void a() { b();
                }
                }) {}
    }
    void m51() {
    try (X x = a(
    new B(),
    c)) {}
    }
    void m52() {
    try (X x =
          a(new B(),
          c, new D() {
          int x; int y;
          })) {}
    }
    void m53() {
    try (X x =
        b -> {
c();
}) {}
    }
    void m54() {
    try (X x =
        new A(new B()) {
  @O
  public void a() { b();
  }
  }; Y y = new A() {
  int x; int y;
  }) {}
    }
    void m55() {
    do {
    } while (
      a.b()
      || c
      || d);
    }
    void m56() {
    do {
    } while (
        a
        || c
        || d);
    }
    void m57() {
    do {
    } while (a.b()
         || c
         || d);
    }
    void m58() {
    x = a[b ? c[
            new B()] : 1];
    }
    void m59() {
    x = a[b][c[
                new B()]];
    }
    void m60() {
    x = b ? c[
    new B()] : 1;
    }
    void m61() {
    b[y = 
          new B()] = 1;
    }
    void m62() {
    x = new A() {
    void a() {
b:
for (;;) {
c();
}
    } };
    }
    void m63() {
    x = new A(d -> new A() {
    void a() {
  int y;
  b:
  for (;;) {
  c();
  }
    } });
    }
    void m64() {
    x = new A() {
    void a() {
      int y;
      b: {
      c();
      }
      b: for (;;) {
      c();
      }
      }
      };
    }
    void m65() {
    try (
        X x =
        new A(new B(),
        c,
        new D())) {}
    }
    void m66() {
    try (
        X x =
            new A(new B()) {
         int x;
         }) {}
    }
    void m67() {
    try (X x = a(
            new B(),
            c); Y y =
            new B()) {}
    }
    void m68() {
    b:
                x();
    }
    void m69() {
    b: x(
    );
    }
    void m70() {
          b: x();
    }
    void m71() {
b: x = 1;
    }
    void m72() {
  b: { x();
  y(); }
    }
    void m73() {
      b: {
      y(); 
      }
    }
    void m74() {
    x = new A() { { if (a) { b();
        c(); } } };
    }
    void m75() {
    x = new A() { { if (a) {
         c(); }
    } };
    }
    void m76() {
    x = new A() { { {
            c(); }
    } };
    }
    void m77() {
    x = new A() { void a() { b();
                c(); } };
    }
    void m78() {
    x = new A() { void a() {
    c(); }
    };
    }
    void m79() {
    x = new A() { static { b();
          c(); }
          };
    }
    void m80() {
    x = new A() { { b();
c(); }
};
    }
}
