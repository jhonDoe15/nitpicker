class Indented11 {
    void m686() {
        class Z {
            @interface Q {
                int[] a() default {
        1
                };
            }
        }
    }
    void m687() {
        class Z {
            @interface Q {
                int[] a() default {
                    1
         };
            }
        }
    }
    void m688() {
        class Z {
            @interface Q {
                int[] a() default
            {
                    1
                };
            }
        }
    }
    void m689() {
        class Z {
            @interface Q {
                int[] a() default
                {
                1,
                    2
                };
            }
        }
    }
    void m690() {
        class Z {
            @interface Q {
                int[] a() default
                {
                    1
    };
            }
        }
    }
    void m691() {
        class Z {
            @interface Q {
                int[] a() default {1,
          2};
            }
        }
    }
    void m692() {
        class Z {
            @interface Q {
int[] a() default {
                    1
                };
            }
        }
    }
    void m693() {
        class Z {
            @interface Q {
                int[] a()
  default {
                    1
                };
            }
        }
    }
    void m694() {
        class Z {
            @interface Q {
                A[] a() default {
      @A(b = 1),
                    @A
                };
            }
        }
    }
    void m695() {
        class Z {
            @interface Q {
                A[] a() default {
                    @A(
        b = 1)
                };
            }
        }
    }
    void m696() {
        class Z {
            @interface Q {
                A a() default
         @A(b = 1);
            }
        }
    }
    void m697() {
        class Z {
            @interface Q {
                A a() default @A(
            b = {1}
                );
            }
        }
    }
    void m698() {
        class Z {
            @interface Q {
                A a() default @A({
                1
                });
            }
        }
    }
    void m699() {
        try (A a = b();
    this.c) {
            a();
        }
    }
    void m700() {
        try (A a = b();
          c.d) {
            a();
        }
    }
    void m701() {
        try (A a = b();
c) {
            a();
        }
    }
    void m702() {
        try (
  c.d;
            A a = b()) {
            a();
        }
    }
    void m703() {
        switch (a) {
            case 1 -> throw
      new A();
        }
    }
    void m704() {
        switch (a) {
            case 1 ->
        throw
                new A();
        }
    }
    void m705() {
        switch (a) {
            case 1 ->
                throw
         new A();
        }
    }
    void m706() {
        switch (a) {
            case 1 -> throw new A(
            b);
        }
    }
    void m707() {
        switch (a) {
            case 1 -> throw a
                .b();
        }
    }
    void m708() {
        switch (a) {
            case 1 -> throw a ? b
    : c;
        }
    }
}
