class Indented02 {
    void m81() {
    a(b -> { c();
  d(); });
    }
    void m82() {
    a(b -> {
      d(); });
    }
    void m83() {
    x = new A() { { b();
        c();
        } };
    }
    void m84() {
    x = new A() { { 
         c(); } };
    }
    void m85() {
    x = new A() { { if (a) { b();
            c();
            } } };
    }
    void m86() {
    x = new A() { { if (a) {
                c(); } } };
    }
    void m87() {
    x = new A() { { if (a) { int y; if (c)
    c(); } } };
    }
    void m88() {
    X[] x = new X[] { a.b,
          c };
    }
    void m89() {
    X[] x = new X[] {   a.b,
c };
    }
    void m90() {
    X[] x = new X[] { // d
  c };
    }
    void m91() {
    x = switch (a) { case 1 -> { 
      yield 1; } };
    }
    void m92() {
    x = switch (a) { case 1 -> { 
        yield new B(
        2, 3); } };
    }
    void m93() {
    x = switch (a) { case 1 -> { if (a) 
         yield new B(
         2, 3); } };
    }
    void m94() {
    x = switch (a) { case 1 -> { c(); yield 3;
            yield 2
            + 3; } };
    }
    void m95() {
    x = switch (a) { case 1: yield 3; case 3:
                yield 2
                + 3; };
    }
    void m96() {
    /* c */ a();
    }
    void m97() {
          /* c */ return;
    }
    void m98() {
/* c */ int x;
    }
    void m99() {
  /* c */ x = 1;
    }
    void m100() {
      /* c */ if (a) {
      /* c */ c(); }
    }
    void m101() {
        /* c */ while (a) {
        /* c */ }
    }
    void m102() {
         /* c */ x = a(
         /* c */ c,
         /* c */ new B(),
         /* c */ b -> {
         /* c */ c();
         /* c */ });
    }
    void m103() {
            /* c */ x = a
            /* c */ + c
            /* c */ ;
    }
    void m104() {
                new A() {
                int x;
                }.b();
    }
    void m105() {
    x = new A() {
    int x;
    }.b();
    }
    void m106() {
    x =
          new A() {
          int x;
          }.b();
    }
    void m107() {
    return
new A() {
int x;
}.b();
    }
    void m108() {
  new A() {
  int x;
  };
    }
    void m109() {
      new A() {
      int x;
      }.b().c(new B() {
      int x; 
      });
    }
    void m110() {
        a(b, c -> switch (c) {
        case D -> 1;
        default -> E;
        });
    }
    void m111() {
        a(b,
            e, c -> switch (c) {
         case D -> 1;
         default -> { c(); }
         });
    }
    void m112() {
        a(b,
            c -> switch (c) {
            case D -> 1;
            default -> { c(); }
            });
    }
    void m113() {
        a(
            b,
            new B() {
                int x;
                }
        );
    }
    void m114() {
        a(
    b,
    new B() {
    int x;
    }
        );
    }
    void m115() {
            a(
        b, c -> {
          d();
          }
          );
    }
    void m116() {
    a(b.c() &&
        b.c().d(
            e -> {
c();
}));
    }
    void m117() {
        a.b(c ->
                d.e(f -> {
  g();
                }));
    }
    void m118() {
        a(b).c(d());
        a(b).c(d -> {
      e();
      });
    }
    void m119() {
        b(e()).c(d -> {
        e();
        });
    }
    void m120() {
        e(c(f())).c(d -> {
         e();
         });
    }
    void m121() {
        a.b(
            c -> {
            e();
            }
            );
    }
    void m122() {
        b(
                c -> {
                e();
                }
        );
    }
    void m123() {
    new A() {
    int x;
    }.b(c, d.e().f());
    }
    void m124() {
          new A() {
          int x;
          @O void b() {
          c();
          }
          }.b(c);
    }
    void m125() {
new A(b) {
int x;
}.b(
c);
    }
    void m126() {
    class B { void c(
    int x
  ); };
    }
    void m127() {
    class B { void c(
    int x
      ) { } };
    }
    void m128() {
    class B { void c(
    int x
        ) throws E; };
    }
    void m129() {
    class B { abstract void c(
    int x
         ); };
    }
    void m130() {
    class B { B(
    int x
            ) {} };
    }
    void m131() {
        a(b,
            e, c -> switch (d) {
                case D -> 1;
                });
    }
    void m132() {
        a(b,
    e, c -> switch (d) {
    case D -> 1;
    });
    }
    void m133() {
        a(b,
          c -> switch (d) {
          case D -> 1;
          });
    }
    void m134() {
        a(b,
c ->
switch (d) {
case D -> 1;
});
    }
    void m135() {
        a(b, c ->
  switch (d) {
  case D -> 1;
  });
    }
    void m136() {
        a(b, c -> d + switch (d) {
      case D -> 1;
      });
    }
    void m137() {
        a(b,
        c + switch (d) {
        case D -> 1;
        });
    }
    void m138() {
        a(b,
            new F(c -> switch (d) {
         case D -> 1;
         }));
    }
    void m139() {
        a(b,
            f(c -> switch (d) {
            case D -> 1;
            }));
    }
    void m140() {
        a(
            c -> switch (d) {
                case D -> 1;
                }
        );
    }
    void m141() {
        x = c -> switch (d) {
    case D -> 1;
    };
    }
    void m142() {
        x =
          c -> switch (d) {
          case D -> 1;
          };
    }
    void m143() {
        a(b -> {
c(); }
        );
    }
    void m144() {
    w(() -> {
        x = b.c(d).e();
        return b.f() == g &&
  b.f().g().h(
  m -> {
  i();
  }
        );
    }, 2);
    }
    void m145() {
    w(() -> {
        x = b.c(d).e();
        return b.f() == g &&
      f(
      m -> {
      i();
      }
        );
    }, 2);
    }
    void m146() {
    return a &&
        b.f().g().h(
        m -> {
        i();
        }
        );
    }
    void m147() {
    a(b).c(d ->
         e.f().g(h -> {
         i();
         }));
    }
    void m148() {
    a(b.c(d())).e(f -> {
            i();
            });
    }
    void m149() {
    a(b.c()).d().e(f -> {
                i();
                });
    }
    void m150() {
    a(b.c(1)).e(f(), g -> {
    i();
    });
    }
    void m151() {
    a.b().c(g -> {
          i();
          });
    }
    void m152() {
    a.b().c(
g -> {
i();
});
    }
    void m153() {
    enum E { A,
  A(b -> {
  c();
  });
    }
    }
    void m154() {
    enum E { A,
      A(1, 
      b -> {
      c();
      });
    }
    }
    void m155() {
    enum E {
        A(1, 
        new B() {
        int x;
        });
    }
    }
    void m156() {
    enum E {
         @O
         A(new B(
         c, d), b -> {
         c();
         });
    }
    }
    void m157() {
    enum E {
            A(new int[] { 1,
            2 }, new int[] {
            2 });
    }
    }
    void m158() {
    x = new int[] { 1,
                /* c */ 2,
                /* c */ b.c(), /* c */
                };
    }
    void m159() {
    return
    new A();
    }
    void m160() {
    return
          new A().b();
    }
    void m161() {
    throw
new A() { }.b();
    }
    void m162() {
    return
  new A().b().c();
    }
    void m163() {
    return (
      new A().b());
    }
    void m164() {
    return
        new A().b;
    }
    void m165() {
    return !
         new A().b();
    }
    void m166() {
    return a +
            new A().b();
    }
}
