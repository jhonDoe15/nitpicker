class Indented05 {
    void m302() {
    if (a) { return;
    }
    }
    void m303() {
    if (a) { b = c; d = e;
        }
    }
    void m304() {
          try { return a;
        } finally { }
    }
    void m305() {
try { int a;
        } finally { }
    }
    void m306() {
  a(b -> { int c = d;
        });
    }
    void m307() {
      a(b -> { c = d;
        });
    }
    void m308() {
        if (a) { b = c;
        }
    }
    void m309() {
         if (a) { int b = c;
        }
    }
    void m310() {
    return
            new D(this) {
        int a;
    };
    }
    void m311() {
    return
                    new D(this) {
                int a;
    };
    }
    void m312() {
    return
                    new D(this) {
    int a;
    };
    }
    void m313() {
    return
                    new D(this) {
    void b() {
          c();
    }
    };
    }
    void m314() {
    throw
                    new D(this) {
int a;
    };
    }
    void m315() {
    return
                    new D() {
  int a;
    };
    }
    void m316() {
    return new D(this) {
      int a;
    };
    }
    void m317() {
    a =
                    new D(this) {
        int a;
    };
    }
    void m318() {
    for (boolean a : new
         boolean[] {b, c})
         d();
    }
    void m319() {
    for (boolean a : new
            int[] {b,
            c}) {
            d();
    }
    }
    void m320() {
    for (boolean a : new
                B()) {
                d();
    }
    }
    void m321() {
    int a = switch (b) {
        case 1 -> 2;
        case 3
    -> 4;
        case 3
    -> {
            yield 4;
        }
        case 4,
    5
    -> 6;
    };
    }
    void m322() {
    switch (b) {
        case 1 -> a();
        case 3
          -> b();
        case 3
          -> {
            a();
        }
    }
    }
    void m323() {
    do { b = c;
d();
    } while (a);
    }
    void m324() {
    if (a) {
        b();
    } else { b = c;
    }
    }
    void m325() {
    try { a(); } finally { b = c;
    }
    }
    void m326() {
    try { a(); } catch (A e) { b = c;
    }
    }
    void m327() {
    synchronized (a) { b = c;
    }
    }
    void m328() {
    while (a) { b = c;
    }
    }
    void m329() {
    for (;;) { b = c;
    }
    }
    void m330() {
    { b = c;
    }
    }
    void m331() {
    try (A a = b) { b = c;
    }
    }
    void m332() {
    try { int b = c;
    } finally { }
    }
    void m333() {
    try { b();
    } finally { }
    }
    void m334() {
    try { return;
    } finally { }
    }
    void m335() {
    try { if (a) {
        b();
        }
    } finally { }
    }
    void m336() {
    try { b = c; d = e;
    } finally { }
    }
    void m337() {
    try {
        a = b; d = e;
            a = b; d = e;
    } finally { }
    }
    void m338() {
    try { a: b();
    } finally { }
    }
    void m339() {
    try { class B { }
    } finally { }
    }
    void m340() {
    return
                    new D(
          a);
    }
    void m341() {
    return
new D[] {
a};
    }
    void m342() {
    return
                    (new D() {
  int a;
  });
    }
    void m343() {
    return a ?
                    new D() {
      int a;
      } : null;
    }
    void m344() {
    int a = switch (b) {
        case 3 ->
        4;
        case c.d
        .e -> 5;
        case 5
            -> 7;
        default
            -> 7;
    };
    }
    void m345() {
    a = switch (b) {
         case 5
            -> 7;
        case 4,
         5 -> 3;
        case 4
         -> 3;
    };
    }
    void m346() {
    return switch (b) {
            case 5
            -> 7;
        case 4,
            5 -> 3;
        case 4
            -> 3;
    };
    }
    void m347() {
    a(switch (b) {
                case 5
            -> 7;
        case 4,
                5 -> 3;
        case 4
                -> 3;
    });
    }
    void m348() {
    int a = switch (b) {
    case 5:
            yield 7;
        case 4,
    5:
            yield 7;
        case 4
    :
            yield 7;
    };
    }
    void m349() {
    class B {
    @O(a
          = { b })
    int d;
    @O(a
        =
          { b })
    int d;
    @O(a
        = {
          b
          })
    int d;
    @O(a
        = { b + c
          + d, e
          })
    int d;
    @O(a = { b
          + d, e, f
          + d, e
          })
    int d;
    @O(a = { b,
        b
          + d
          + e
          })
    int d;
    @O(a = { b,
        @P(d), @P(
          e)
          })
    int d;
    @O({ b
          + d})
    int d;
    }
    }
    void m350() {
    int[] a = { b
+ c, d
+ c,
        d
+ c,
};
    }
    void m351() {
    class B {
    @O void a()
  throws A {}
    @O void a() throws
  A {}
    @O void a() throws A,
  B {}
    @O void a
  () throws A,
  B {}
    @O int a,
  b;
    @O int a
  = b;
    @O void a(int b,
  int c) {}
    @O void a(int
  c) {}
    @O void a(
  int c) {}
    @O public int
  c() {}
    @O int
  c()
  throws A {}
    @O C<D,
  E> c() {}
    @O int[
  ] c() {}
    @O A
  .B c() {}
    @O <A>
  int c() {}
    @O <A,
  B> int c() {}
    @O <A> int
  c() {}
    @O(
            b) <A>
  int c() {}
    @O
  <A>
  int c() {}
    }
    }
    void m352() {
    class B {
    @O int
      a = 1;
    @O int a = 1 +
      2;
    @O public int
      a = 1;
    @O public
      int a = 1;
    @O public @P int
      a = 1;
    @O public @P
      int a = 1;
    @O B() 
      throws A {}
    @O
    B(
      int a) {}
    @O class
      C {}
    @O class C
      extends D {}
    @O enum C
      implements D { A }
    @O interface
      D { }
    }
    }
    void m353() {
    int[] a = { b(c)
        + c, b(c)
        + c, b(c)
        .d(), b.c(d)
        .d()
        + e
        };
    }
    void m354() {
    int[] a = { b(c)
         .d()
         };
    }
    void m355() {
    int[] a = { b,
        b.c()
            + d,
        b.c()
            .d()
            };
    }
    void m356() {
    int[] a = { c(
                d), (a)
                b, a ? b
                : c, a -> {
        }, new A(
                b), -a
                .b, a.b
                .c, a[
                1], a
                };
    }
    void m357() {
    class B {
    @O(a = b
    + c)
    void c() {}
    @O({ a.b(c)
    + c, @P
    (a), @P(b =
    c), a.b
    .c
    })
    void c() {}
    void a()
    throws A,
    B {}
    void a() throws
    A.
    B {}
    }
    }
    void m358() {
    try { interface B { }
    } finally { }
    }
    void m359() {
    try { int b;
    } finally { }
    }
    void m360() {
    try { enum B { }
    } finally { }
    }
    void m361() {
    int[] a = { b + c[
      1], c[
      1] + b, c[
      d()], c[
      1
      + 1], c
      [1], c[1][
      2]
      };
    }
}
