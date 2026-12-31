class Indented08 {
    void m497() {
    a(
        """
        b
        """, d);
    }
    void m498() {
    return """
         b
         """;
    }
    void m499() {
    int[] a = { """
            b
            """ };
    }
    void m500() {
    int a = b + """
                b
                """ + c;
    }
    void m501() {
    a(b,
    """
    b
    """.c(d)
    .e());
    }
    void m502() {
        if (a) { a: b();
        }
    }
    void m503() {
        for (;;) { a: b();
        }
    }
    void m504() {
        b(); { a: b: c();
        }
    }
    void m505() {
        b(); a: { b(); }
    }
    void m506() {
        if (a) { a: for (;;) { }
        }
    }
    void m507() {
        for (;;) { a: for (;;) { }
        }
    }
    void m508() {
        b(); { a: if (a) b();
        }
    }
    void m509() {
        b(); a: return;
    }
    void m510() {
        if (a) { a: while (a) b();
        }
    }
    void m511() {
        for (;;) { a: while (a) b();
        }
    }
    void m512() {
        b(); { a: switch (a) { }
        }
    }
    void m513() {
        b(); a: try { } finally { }
    }
    void m514() {
        if (a) { a: break a;
        }
    }
    void m515() {
        for (;;) { a: break a;
        }
    }
    void m516() {
        b(); { a: do { } while (a);
        }
    }
    void m517() {
        b(); a: a = 1;
    }
    void m518() {
        if (a) { a: synchronized (a) { }
        }
    }
    void m519() {
        for (;;) { a: synchronized (a) { }
        }
    }
    void m520() {
        b(); { a: throw a;
        }
    }
    void m521() {
        b(); a: ;
    }
    void m522() {
        if (a) { a: new A();
        }
    }
    void m523() {
        for (;;) { a: new A();
        }
    }
    void m524() {
        b(); { a: a.b().c();
        }
    }
    void m525() {
        b(); a: i++;
    }
    void m526() {
        if (a) { a: throw new A();
        }
    }
    void m527() {
        for (;;) { a: throw new A();
        }
    }
    void m528() {
        switch (a) {
            case 1:
    case 2: return 1;
        }
    }
    void m529() {
        switch (a) {
          case 1: case 2: return 1;
        }
    }
    void m530() {
        switch (a) {
            case 1: case 2: a();
        }
    }
    void m531() {
        switch (a) {
  case 1: break;
        }
    }
    void m532() {
        switch (a) {
            case 1:
      case 2: int x = 1;
        }
    }
    void m533() {
        switch (a) {
        case 1: case 2: int x = 1;
        }
    }
    void m534() {
        switch (a) {
            case 1: case 2: if (a) { b(); }
        }
    }
    void m535() {
        switch (a) {
            case 1: throw a;
        }
    }
    void m536() {
        switch (a) {
            case 1:
                case 2: { a(); }
        }
    }
    void m537() {
        switch (a) {
    case 1: case 2: { a(); }
        }
    }
    void m538() {
        switch (a) {
            case 1: case 2: a: b();
        }
    }
    void m539() {
        switch (a) {
case 1: for (;;) { }
        }
    }
    void m540() {
        switch (a) {
            case 1:
  case 2: yield 1;
        }
    }
    void m541() {
        switch (a) {
      case 1: case 2: yield 1;
        }
    }
    void m542() {
        switch (a) {
            case 1: case 2: continue;
        }
    }
    void m543() {
        switch (a) {
         case 1: class Z { }
        }
    }
    void m544() {
        switch (a) {
            case 1:
            case 2: ;
        }
    }
    void m545() {
        switch (a) {
                case 1: case 2: ;
        }
    }
    void m546() {
        switch (a) {
            case 1: case 2: do { } while (a);
        }
    }
    void m547() {
        switch (a) {
          case 1: a.b().c();
        }
    }
    void m548() {
        switch (a) {
            case 1:
case 2: i++;
        }
    }
    void m549() {
        switch (a) {
  case 1: case 2: i++;
        }
    }
    void m550() {
        switch (a) {
            case 1:
            case 2: return 1;
      b();
                break;
            default: a();
        }
    }
    void m551() {
        switch (a) {
        case 1:
            case 2:
            default: return 1;
                b();
        }
    }
    void m552() {
        switch (a) {
            case 1:
            case 2:
            default: return 1;
         b();
        }
    }
    void m553() {
        switch (a) {
            case 1:
            case 2: return 1; b();
        }
    }
    void m554() {
        switch (a) {
            case 1:
            case 2: a(
                b);
                return 1;
        }
    }
    void m555() {
        switch (a) {
            case 1:
            case 2: a();
    b();
                break;
            default: a();
        }
    }
    void m556() {
        switch (a) {
          case 1:
            case 2:
            default: a();
                b();
        }
    }
    void m557() {
        switch (a) {
            case 1:
            case 2:
            default: a();
b();
        }
    }
    void m558() {
        switch (a) {
            case 1:
  case 2: a(); b();
        }
    }
    void m559() {
        switch (a) {
            case 1:
            case 2: a(
                b);
      a();
        }
    }
    void m560() {
        switch (a) {
            case 1:
            case 2: break;
        b();
                break;
            default: a();
        }
    }
    void m561() {
        switch (a) {
         case 1:
            case 2:
            default: break;
                b();
        }
    }
    void m562() {
        switch (a) {
            case 1:
            case 2:
            default: break;
            b();
        }
    }
    void m563() {
        switch (a) {
            case 1:
                case 2: break; b();
        }
    }
    void m564() {
        switch (a) {
            case 1:
            case 2: a(
                b);
    break;
        }
    }
    void m565() {
        switch (a) {
            case 1 -> {
          { a(); }
            }
        }
    }
    void m566() {
        switch (a) {
            case 1 -> {
                {
a(); }
            }
        }
    }
    void m567() {
        switch (a) {
            case 1: {
                {
  a();
                }
            }
        }
    }
    void m568() {
        switch (a) {
            case 1: {
                { a();
      }
            }
        }
    }
    void m569() {
        switch (a) {
            case 1:
        {
                    a(); }
        }
    }
    void m570() {
        a(() -> {
         {
                a();
            }
        });
    }
    void m571() {
        a(() -> {
            { a();
            }
        });
    }
    void m572() {
        a = b -> {
            {
                a();
                }
        };
    }
    void m573() {
        if (a) {
    { a(); }
        }
    }
    void m574() {
        if (a) {
            {
          a(); }
        }
    }
    void m575() {
        if (a)
        {
            {
a();
            }
        }
    }
    void m576() {
        if (a)
        {
            { a();
  }
        }
    }
    void m577() {
        {
      {
                a(); }
        }
    }
    void m578() {
        for (;;) {
        {
                a();
            }
        }
    }
    void m579() {
        for (;;) {
         { a();
            }
        }
    }
    void m580() {
        try {
            {
                a();
            }
        } finally { }
    }
    void m581() {
        try
        {
                { a(); }
        }
        finally { }
    }
}
