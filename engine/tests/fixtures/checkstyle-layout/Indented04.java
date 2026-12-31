class Indented04 {
    void m241() {
    x = new A("a",
          b, c -> {
          d();
          }, 1);
    }
    void m242() {
    x = new A("a",
b ? d : c -> {
d();
}, 1);
    }
    void m243() {
    x = new A[] { a,
  (B) c -> {
  d();
  }, b, d -> {
  d();
  } };
    }
    void m244() {
    x = new A[] {
      (B) c -> {
      d();
      }, b, d -> {
      d();
      } };
    }
    void m245() {
    x =
        new A(
        (B) c -> {
        d();
        }, b, d -> {
        d();
        });
    }
    void m246() {
    a(
         (B) c -> {
         d();
         }, b, d -> {
         d();
         });
    }
    void m247() {
    a(b, new A(
            (B) c -> {
            d();
            }));
    }
    void m248() {
    a(b, new A(1,
                (B) c -> {
                d();
                }));
    }
    void m249() {
    a(b, new A(1,
    (B) c -> {
    d();
    }
    ));
    }
    void m250() {
    return (B) c -> {
          d();
          };
    }
    void m251() {
    return
(B) c -> {
d();
};
    }
    void m252() {
    B x =
  (B) c -> {
  d();
  };
    }
    void m253() {
    B x = b ?
      (B) c -> {
      d();
      } : d -> {
      e();
      };
    }
    void m254() {
    B x = b ? c :
        d -> {
        e();
        };
    }
    void m255() {
    return b ? c :
         d -> {
         e();
         };
    }
    void m256() {
    return b
            ? c -> {
            c();
            }
            : d -> {
            e();
            };
    }
    void m257() {
    enum E { A, B(
                (F) a -> {
                b();
                }), 
                C(1,
                2, a -> {
                b();
                }), 
                D(a ? b -> {
                b();
                } : c -> {
                b();
                });
    }
    }
    void m258() {
    a(b, c ? d -> {
    e();
    } : f -> {
    e();
    });
    }
    void m259() {
    a(b,
          c ? d -> {
          e();
          } : f -> {
          e();
          });
    }
    void m260() {
    a(1, b,
c ? d -> {
e();
} : f -> {
e();
});
    }
    void m261() {
    a(b -> c ->
  d -> {
  e();
  });
    }
    void m262() {
    a = b -> c ->
      d -> {
      e();
      };
    }
    void m263() {
    a = b
        -> c -> {
        e();
        };
    }
    void m264() {
    a = b
         -> {
         e();
         };
    }
    void m265() {
    a = (b,
            c) -> {
            e();
            };
    }
    void m266() {
    a(d, (b,
                c) -> {
                e();
                });
    }
    void m267() {
    a(d,
    (B b,
    C c) -> {
    e();
    });
    }
    void m268() {
    a(d,
          (B b,
          C c)
          -> {
          e();
          });
    }
    void m269() {
    a(d,
b ->
{
e();
});
    }
    void m270() {
    a(b ->
  {
  e();
  });
    }
    void m271() {
    a = b ->
      {
      e();
      };
    }
    void m272() {
    return b ->
        c(d,
        e);
    }
    void m273() {
    a(new A(b, new C(
         d -> {
         e();
         })));
    }
    void m274() {
    a(new A(b, c(
            d -> {
            e();
            })));
    }
    void m275() {
    a(new A(b,
                new C(1, d -> {
                e();
                })));
    }
    void m276() {
    x = new A() {
    void a()
    {
    b();
    }
    };
    }
    void m277() {
    x = new A() {
          static
          {
          b();
          }
          };
    }
    void m278() {
    x = new A() {
void a() {
if (b)
{
b();
}
else
{
b();
}
}
};
    }
    void m279() {
    x = new A() {
  void a() {
  switch (b)
  {
  case 1:
  b();
  {
  c();
  }
  case 2: {
  c();
  }
  }
  switch (b)
  {
  case 1 ->
  {
  c();
  }
  case 2 -> {
  c();
  }
  case 3 -> c();
  case 4 ->
  c();
  }
  }
  };
    }
    void m280() {
    a(d,
      b -> {
      e();
      {
      e();
      }
      });
    }
    void m281() {
    class B
        {
        int c;
        class D
        {
        int e;
        }
        }
    }
    void m282() {
    x = new A()
         {
         int c;
         void b()
         {
         c();
         }
         };
    }
    void m283() {
    x(1,
            new A()
            {
            int c;
            void b()
            {
            c();
            }
            });
    }
    void m284() {
    a = (b) -> {
                };
    }
    void m285() {
    a = (b)
    ->
    c();
    }
    void m286() {
    a(b,
          c
          ->
          d());
    }
    void m287() {
    class B {
        @O(
c)
int d;
        @O(
c)
void d() {}
        @O(
c)
@P(
d)
void d() {}
        @O
        @P(
d)
void d() {}
        @O @P(
d)
void d() {}
        public @P(
d)
void d() {}
        @P(
d) void
d() {}
        @P void
d() {}
        @P int
d;
        @P
public
int
d;
        public
int
d;
        public void
d(int b,
int c) {}
        @P(d =
e, f = 
g) void d() {}
    }
    }
    void m288() {
    a(b
  -> {
  e();
  });
    }
    void m289() {
    a(d, b
      -> {
      e();
      });
    }
    void m290() {
    a(d, b
        -> e());
    }
    void m291() {
    if
         (a
         == b)
         c();
    }
    void m292() {
    if (a
            == b)
            c();
    }
    void m293() {
    while
                (a
                == b)
                c();
    }
    void m294() {
    C<D,
    E> c = 1;
    }
    void m295() {
    class B {
          class
          C { }
          enum
          E {}
          public class
          C { }
    }
    }
    void m296() {
    x = new
B(c,
d);
    }
    void m297() {
    try { b = c();
  d();
    } finally { }
    }
    void m298() {
    try { b();
      d();
    } finally { }
    }
    void m299() {
    if (a) { b = c;
        d();
    }
    }
    void m300() {
    if (a) { int b = c;
         d();
    }
    }
    void m301() {
    a(b -> { c = d;
            d();
    });
    }
}
