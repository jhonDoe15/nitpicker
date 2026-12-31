class Indented06 {
    void m362() {
    int[] a = {
        c[
        1],
        c[
        1
        + 1
        ],
        c
        [1] + 2, a.b(c[
        1])
        };
    }
    void m363() {
    int a = c[
         1];
    }
    void m364() {
    a = c[
            1];
    }
    void m365() {
    a(c[
                1], new int[] {b[
                1]});
    }
    void m366() {
    a = c
    [1];
    }
    void m367() {
    a = c[1]
          [1];
    }
    void m368() {
    a = c[1]
+ c[
1];
    }
    void m369() {
    c[
  1] = 5;
    }
    void m370() {
    c
      [1] = 5;
    }
    void m371() {
    c[1]
        = 5;
    }
    void m372() {
    a = c[1]
         .d[
         1
         ];
    }
    void m373() {
    a[1
            + 2]++;
    }
    void m374() {
    a(c
                [1], b[
                1],
                b[1]);
    }
    void m375() {
    if (a[
    1] == b[
    2] || c
    [1])
    c();
    }
    void m376() {
    return c[
          1];
    }
    void m377() {
    return c
[1];
    }
    void m378() {
    return c[1]
  + 2;
    }
    void m379() {
    a.b(c)[
      1] = 3;
    }
    void m380() {
    a = b(c)[
        1][
        2] + 3;
    }
    void m381() {
         c[1] = 5;
    }
    void m382() {
            c
            [1] = 5;
    }
    void m383() {
    return
                c[1];
    }
    void m384() {
    return
    c[1] + 2;
    }
    void m385() {
    if (
          a[1] == 2)
          c();
    }
    void m386() {
    a(
a[1] == 2);
    }
    void m387() {
    a = b ?
  a[1] : 2;
    }
    void m388() {
    a =
      a[1];
    }
    void m389() {
        a[1]++;
    }
    void m390() {
    for (int i = 0; i <
         a[1]; a
         [1]++)
         b();
    }
    void m391() {
    a = new int[c[
            1]];
    }
    void m392() {
    if (a) b =
                c;
    }
    void m393() {
    if (a
            && b) b =
    c;
    }
    void m394() {
    if (a
            && b) return
          c;
    }
    void m395() {
    if (a
            && b) b(
c);
    }
    void m396() {
    if (a
            && b) b(c)
  .d();
    }
    void m397() {
    if (a
            && b) b =
      c;
    }
    void m398() {
    for (int i =
            1; i <
        2; i +=
        3)
            a();
    }
    void m399() {
    for (int i = 1; i <
         2; i +=
         3)
            a();
    }
    void m400() {
    for (int i = 1;
            i < 2; i +=
            3)
            a();
    }
    void m401() {
    while (a
            .b()) c =
                d;
    }
    void m402() {
    while (a
            .b() && c ==
    d) e();
    }
    void m403() {
    if (a) {
        b();
    } else c =
          d;
    }
    void m404() {
    if (a) {
        b();
    } else
            c =
d;
    }
    void m405() {
    do a =
  b; while (c ==
  d);
    }
    void m406() {
    for (A a :
      b) c =
      d;
    }
    void m407() {
    for (A
            a : b.c +
        d) c =
        d;
    }
    void m408() {
    for (;
            a <
         b;) c();
    }
    void m409() {
    return switch (a) {
        case B -> c -
            1;
        case B
            -> c -
            1;
        case B -> c.d(
            1);
        case B -> c ? d
            : 1;
        case B ->
                c -
            1;
        case B -> throw
            c;
    };
    }
    void m410() {
    switch (a) {
        case B -> c =
                1;
        case B
            -> c =
                1;
        case B -> c.d(
                1);
        case B ->
                c =
                1;
    }
    }
    void m411() {
    a = switch (a) {
        case B, D -> c -
    1;
        case B,
            D -> c -
    1;
        case B -> {
            yield 1;
        }
        case B -> (c -
    1);
    };
    }
    void m412() {
    class B {
    @O
    public @P int c(int
          d) {}
    @O
    public int c(int
          d) {}
    @O
    public @P int c() throws
          D {}
    @O
    public @P int c = 1 +
          2;
    public @P int c(int
          d) {}
    public @P int c = 1 +
          2;
    public @P(1) int c(int
          d) {}
    public static @P int c(int
          d) {}
    public @P int
          c(int d) {}
    public @P
          int c(int d) {}
    @O
    public @P
          int c(int d) {}
    @O public
          int c(int d) {}
    @O public
            int c(int
          d) {}
    int c(@P int
          d) {}
    @O
    int c(@P int
          d) {}
    @O
    int c(int
          d) {}
    @O static
    int c(int
          d) {}
    }
    }
    void m413() {
    if (
a) { b(c);
    }
    }
    void m414() {
    if (
  a) { b = c;
    }
    }
    void m415() {
    if (a
      ) { b = c;
    }
    }
    void m416() {
    if (a(
        b)) { b = c;
    }
    }
    void m417() {
    for (int a = 1;
         b;) { b = c;
    }
    }
    void m418() {
    while (
            a) { b = c;
    }
    }
    void m419() {
    class B {
    void a(
                int b) { c = d;
    }
    void a(int
                b) { c();
    }
    void a() throws
                B { c();
    }
    class C
                extends D { int c;
    }
    }
    }
    void m420() {
    a(b,
    c -> { d = e;
    });
    }
    void m421() {
    a(b,
          d(new C() { int c;
    }));
    }
    void m422() {
    a(
c -> { return a;
    });
    }
    void m423() {
    try (A a =
  b) { b = c;
    }
    }
    void m424() {
    synchronized (
      b) { b = c;
    }
    }
    void m425() {
    try { } catch (A
        b) { b = c;
    }
    }
    void m426() {
    class A
    {
      class B {
         int c;
      }
      class C {
         int c; }
        enum B {
         A;
         int c;
        }
        interface D {
         int c();
        }
        record D(int a) {
         D { }
        }
        void a() {
         int c;
        }
    }
    }
    void m427() {
    class B {
    @O
    public
            static @P int c(int
            d) {}
    @O public
            static @P int c(int
            d) {}
    }
    }
    void m428() {
    class B {
    @O
    public
                static
                @P
                final
                int c(int
                d) {}
    }
    }
    void m429() {
    class B {
    @O
    public
    static
    @P final int c(int
    d,
    int e) {}
    }
    }
    void m430() {
    class B {
    @O
    public
          static
          final int c(int
          d,
          int e) {}
    @O
    public @P(
          a) static
          final int c(int
          d,
          int e) {}
    }
    }
}
