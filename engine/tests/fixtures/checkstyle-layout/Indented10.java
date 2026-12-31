class Indented10 {
    void m627() {
        new A()
        {
            int a;
            void f()
            {
                {
                    a();
    }
            }
        };
    }
    void m628() {
        class Z {
            @interface Q
            {
                int a();
          }
        }
    }
    void m629() {
class Z {
            public @interface Q
            {
                int a();
            }
        }
    }
    void m630() {
        class Z {
  static
            {
                {
                    a();
                }
            }
            {
                a();
            }
        }
    }
    void m631() {
        class Z {
            static
            {
                {
                    a();
                }
            }
            {
      a();
            }
        }
    }
    void m632() {
        {
            {
                {
                    a();
        }
            }
        }
    }
    void m633() {
        for (int a : b)
        {
            {
                {
         a();
                }
            }
        }
    }
    void m634() {
        switch (a)
        {
            case 1:
            {
                a();
            }
            case 2 :
                {
                    a();
                }
                break;
        }
    }
    void m635() {
        switch (a)
        {
            case 1:
            {
                a();
            }
            case 2 :
                {
                    a();
                }
                break;
        }
    }
    void m636() {
        switch (a)
        {
            case 1 ->
            {
                {
    a();
                }
            }
        }
    }
    void m637() {
        synchronized (a)
        {
            {
          a();
            }
        }
    }
    void m638() {
        do
        {
            {
                a();
}
        }
        while (a);
    }
    void m639() {
        if (a)
        {
            a();
        }
  else if (b)
        {
            {
                a();
            }
        }
        else
        {
            {
                a();
            }
        }
    }
    void m640() {
        if (a)
        {
            a();
        }
        else if (b)
        {
            {
                a();
            }
        }
        else
      {
            {
                a();
            }
        }
    }
    void m641() {
        a:
        {
        a();
        }
    }
    void m642() {
        a(() ->
        {
            {
                a();
            }
         });
    }
    void m643() {
        switch (a) {
            case 1:
            break; case 2:
                c();
        }
    }
    void m644() {
        switch (a) {
                case 1: break; default:
                c();
        }
    }
    void m645() {
        switch (a) {
            case 1:
    break; case 2: return;
                c();
        }
    }
    void m646() {
        switch (a) {
          case 1: return; case 2: b();
                c();
        }
    }
    void m647() {
        switch (a) {
            case 1:
return; case 2: {
            }
                c();
        }
    }
    void m648() {
        switch (a) {
  case 1: a(); case 2:
                c();
        }
    }
    void m649() {
        switch (a) {
            case 1:
      a(); case 2: case 3: b();
                c();
        }
    }
    void m650() {
        switch (a) {
        case 1: a(); case 2: return;
                c();
        }
    }
    void m651() {
        switch (a) {
            case 1:
         { } default:
                c();
        }
    }
    void m652() {
        switch (a) {
            case 1: { } case 2: {
            }
                c();
        }
    }
    void m653() {
        switch (a) {
            case 1:
                b: a(); case 2: b();
                c();
        }
    }
    void m654() {
        switch (a) {
    case 1: b: a(); case 2: case 3: b();
                c();
        }
    }
    void m655() {
        switch (a) {
            case 1:
          if (a) b(); case 2:
                c();
        }
    }
    void m656() {
        switch (a) {
case 1: if (a) b(); default:
                c();
        }
    }
    void m657() {
        switch (a) {
            case 1:
  if (a) b(); case 2: return;
                c();
        }
    }
    void m658() {
        switch (a) {
            case 1 ->
      b(); case 2 -> c();
        }
    }
    void m659() {
        int z = switch (a) {
            case 1 -> {
        if (a) { yield a(
                b);
                }
            }
        };
    }
    void m660() {
        int z = switch (a) {
            case 1 -> {
         for (;;) { yield a(
                b);
                }
            }
        };
    }
    void m661() {
        int z = switch (a) {
            case 1 -> {
            while (a) { yield a(
                b);
                }
            }
        };
    }
    void m662() {
        int z = switch (a) {
            case 1 -> {
                try { yield a(
                b);
                } finally { }
            }
        };
    }
    void m663() {
        int z = switch (a) {
            case 1 -> {
    { yield a(
                b);
                }
            }
        };
    }
    void m664() {
        int z = switch (a) {
            case 1 -> {
          synchronized (a) { yield a(
                b);
                }
            }
        };
    }
    void m665() {
        int z = switch (a) {
            case 1 -> {
do { yield a(
                b);
                } while (a);
            }
        };
    }
    void m666() {
        int z = switch (a) {
  case 1: { yield 1;
            }
        };
    }
    void m667() {
        b(); a(
      b);
    }
    void m668() {
        if (a) { a(
        b);
        }
    }
    void m669() {
        a(() -> { a(
         b);
        });
    }
    void m670() {
        switch (a) { case 1: a(
            b);
        }
    }
    void m671() {
        switch (a) {
            case 1: a(
                b);
        }
    }
    void m672() {
        switch (a) {
            case 1:
                b(); a(
    b);
        }
    }
    void m673() {
        switch (a) {
            case 1:
            case 2: a(
          1);
        }
    }
    void m674() {
        switch (a) {
            case 1:
            case 2: a(
b(c));
        }
    }
    void m675() {
        switch (a) {
            case 1:
            case 2: a(c,
  b.c());
        }
    }
    void m676() {
        switch (a) {
            case 1:
            case 2: a(c,
      b.d);
        }
    }
    void m677() {
        switch (a) {
            case 1:
            case 2: a(c,
        new A());
        }
    }
    void m678() {
        switch (a) {
            case 1:
            case 2: a(c,
         b + c);
        }
    }
    void m679() {
        switch (a) {
            case 1:
            case 2: a(c
            );
        }
    }
    void m680() {
        switch (a) {
            case 1:
            case 2: a(c)
                .b();
        }
    }
    void m681() {
        switch (a) {
            case 1:
            case 2: a(() -> {
    b();
            });
        }
    }
    void m682() {
        switch (a) {
            case 1:
            case 2: x = a(
          b);
        }
    }
    void m683() {
        switch (a) {
            case 1:
            case 2: return a(
b);
        }
    }
    void m684() {
        switch (a) {
            case 1:
            case 2: int d = a(
  b);
        }
    }
    void m685() {
        switch (a) {
            case 1:
            case 2: throw new A(
      b);
        }
    }
}
