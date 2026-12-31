class Indented07 {
    void m431() {
    class B {
    C<D,
E> c;
    C<D,
E> c = 1;
    private C<D,
E> c = 1;
    private
C<D,
E> c = 1;
    C<D,
E> c() {}
    private C<D,
E> c() {}
    private
C<D,
E> c() {}
    D
.E c() {}
    D
.E c;
    }
    }
    void m432() {
    new B() {
        C<D,
  E> c;
        C<D,
  E> c() {}
    };
    }
    void m433() {
    for (C<D,
      E> c : d) { }
    }
    void m434() {
    final C<D,
        E> c = 1;
    }
    void m435() {
    C
         .D c;
    }
    void m436() {
    C[
            ] c;
    }
    void m437() {
    class B {
    @P(
                a) void d() {}
    @P(a = 1,
                b = 2,
                c = 3) void d() {}
    @P(a = 1,
                b = 2,
                c = 3) int d;
    @O @P(a = 1,
                b = 2,
                c = 3) int d;
    @O
    @P(a = 1,
                b = 2,
                c = 3) int d;
    @O
                @P(a = 1,
                b = 2,
                c = 3) void d(int a,
                int b,
                int c) {}
    void a(@P(
                b) int d,
                @O int e) {}
    @O class C
                extends D
                implements E { }
    @O class
                C<A,
                B>
                extends D
                implements E { }
    }
    }
    void m438() {
    class B {
    @P(a
    )
    int d;
    @P(
    a = {
    b
    }
    )
    int d;
    @P(a = {
    b
    }, c = d
    + e
    )
    int d;
    @P(
    @P(
    b)
    )
    int d;
    }
    }
    void m439() {
    @O int a =
          b;
    }
    void m440() {
    @O
int a =
b;
    }
    void m441() {
    @O(a = 1,
  b = 1) final
  int a =
  b = 2,
  c;
    }
    void m442() {
    for (
      A.B a : c) d();
    }
    void m443() {
    for (
        final A.B a : c) d();
    }
    void m444() {
    for (
         @D A.B a : c) d();
    }
    void m445() {
    for (
            A.B a = 1;;) d();
    }
    void m446() {
    for (
                A[] a = 1;;) d();
    }
    void m447() {
    for (A
    .B a : c) d();
    }
    void m448() {
    for (A[]
          a : c) d();
    }
    void m449() {
    if (a) { int b
= c;
d();
    }
    }
    void m450() {
    if (a) { int[] b =
  {c,
  d};
    }
    }
    void m451() {
    b(); int c =
      d;
    }
    void m452() {
    b(); @O int c =
        d,
        e;
    }
    void m453() {
    b(); @O(a = b,
         c = d) int c =
         d,
         e;
    }
    void m454() {
    b(); class C
            extends D { }
    }
    void m455() {
    b(); class C {
                int a;
    }
    }
    void m456() {
    if (a
    && b) { b = c;
    }
    }
    void m457() {
    while (a
          && b) { b = c;
    }
    }
    void m458() {
    for (int a = 1; a <
b;) { b = c;
    }
    }
    void m459() {
    synchronized (a
  .b) { b = c;
    }
    }
    void m460() {
    if (a
      && b) { b(c);
    }
    }
    void m461() {
    if (a
        && b) { int b = c;
    }
    }
    void m462() {
    if (a
         && b) { return b;
    }
    }
    void m463() {
    a.b(
            );
    }
    void m464() {
    b(
                );
    }
    void m465() {
    a = b(
    );
    }
    void m466() {
    a.b(c).d(
          );
    }
    void m467() {
    return b(
);
    }
    void m468() {
    a.b(c(
  ));
    }
    void m469() {
    int c = b(
      );
    }
    void m470() {
    new C(
        );
    }
    void m471() {
    a(new C(
         ));
    }
    void m472() {
    a.b(c)
            .d(
            );
    }
    void m473() {
    if (a(
                )) { }
    }
    void m474() {
    class B {
    @O
            void a()
    throws A {}
    @O
    public
            void a()
    throws A {}
    public
            void a()
    throws A {}
    public
            static
                void a()
    throws A {}
    public
            C
                .D a()
    throws A {}
    public
            C a(
                    int b)
    throws A {}
    @O
            public void
                a()
    throws A {}
    @O B(
            int b)
    throws A {}
    @O
            B(
              int b)
    throws A {}
    <A
            , B> void
                a()
    throws A {}
    }
    }
    void m475() {
    switch (a) {
        case 1: b();
          c();
        case 2: b = c;
          c();
          break;
        case 3: int b = c;
          c = d;
        case 4:
          c = d; d = e;
          c = d;
    }
    }
    void m476() {
    switch (a) {
        case 1: if (b)
            c();
c();
        case 5: { a();
            }
c();
        case 6: a(); b();
c();
    }
    }
    void m477() {
    record B(int a,
  int b,
  int c) { }
    }
    void m478() {
    record B(
      int c
      ) { }
    }
    void m479() {
    @O record B(int a,
        int b,
        int c) { }
    }
    void m480() {
    class B {
    @O
    private
         @P C a(D b
            ) { }
    @O
    private
         @P C a(D b
            );
    B(int a,
         int b
         ) { this(
         ); }
    B() { super(
         ); }
    B() {
        super(
         );
        }
    @interface C {
        int a(
         ) default 1;
        int b()
         default 1;
        @O int b()
         default 1;
    }
    }
    }
    void m481() {
    try
            (A a = b) {
    }
    }
    void m482() {
    class B {
    @O({
        @P(a = 1,
            c =
                { 1 }, d = {
                1 }) })
    int d;
    @O(a =
                { 1 })
    int d;
    }
    }
    void m483() {
    int[][] a = {
        new int[]
    { 1 }, {
    1 }
    };
    }
    void m484() {
    a(() ->
          new D(b), c);
    }
    void m485() {
    class B {
    static A a = b(
        () ->
new D(b), c);
    }
    }
    void m486() {
    a = b.<C>c(
        () ->
  new D(b));
    }
    void m487() {
    a = b.<C>c(
      () ->
        new D(b));
    }
    void m488() {
    a = b.<C>c(
        () ->
           new D(b));
    }
    void m489() {
    a = b.<C>c(d,
         e -> new D(b), e ->
         new D(b), 
         e -> new E() {
         int a;
      });
    }
    void m490() {
    a = b.<C>c(
            () ->
            d(
            e
            ));
    }
    void m491() {
    return (b) ->
                new D();
    }
    void m492() {
    return
    (b) ->
    new D();
    }
    void m493() {
    B a =
          (b) ->
          new D();
    }
    void m494() {
    a = """
b
""";
    }
    void m495() {
    a("""
  b
  """);
    }
    void m496() {
    a("""
      b
      """, c, """
      b
      """.d());
    }
}
