package refactorswitch;

class HoistedLocals {
  void f(Object... o) {}

  void simple(int c) {
    switch (c) {
      case 1:
        int y = 1;
        f(y);
        break;
      case 2:
        y = 2;
        f(y);
        break;
      default:
        break;
    }
  }

  void annotated(int c) {
    switch (c) {
      case 1:
        @SuppressWarnings("x") int y = 1;
        f(y);
        break;
      default:
        y = 2;
        f(y);
    }
  }

  void finalFlag(int c) {
    switch (c) {
      case 1:
        final int y;
        y = 1;
        f(y);
        break;
      default:
        y = 2;
        f(y);
    }
  }

  void commented(int c) {
    switch (c) {
      case 1:
        int /* note */ y = 1;
        f(y);
        break;
      default:
        y = 2;
        f(y);
    }
  }

  void varType(int c) {
    switch (c) {
      case 1:
        var y = 1;
        f(y);
        break;
      default:
        y = 2;
        f(y);
    }
  }

  void varString(int c) {
    switch (c) {
      case 1:
        var y = "a";
        f(y);
        break;
      default:
        y = "b";
        f(y);
    }
  }

  void varList(int c) {
    switch (c) {
      case 1:
        var y = new java.util.ArrayList<String>();
        f(y);
        break;
      default:
        y = new java.util.ArrayList<>();
        f(y);
    }
  }

  void labeled(int c) {
    lbl: switch (c) {
      case 1:
        int y = 1;
        f(y);
        break;
      default:
        y = 2;
        f(y);
    }
  }

  void conflict(int c) {
    switch (c) {
      case 1:
        int y = 1;
        f(y);
        break;
      case 2:
        y = 2;
        Runnable r = () -> { int z = 0; };
        f(y, r);
        break;
      default:
        Object o = new Object() { int y = 3; };
        f(o);
    }
  }

  void array(int c) {
    switch (c) {
      case 1:
        int[] y = {1};
        f(y);
        break;
      default:
        y = new int[0];
        f(y);
    }
  }

  void order(int c) {
    switch (c) {
      case 1:
        int a = 1;
        int b = 2;
        f(a, b);
        break;
      case 2:
        b = 3;
        f(b);
        break;
      default:
        a = 4;
        f(a);
    }
  }

  void notReferenced(int c) {
    switch (c) {
      case 1:
        int y = 1;
        f(y);
        break;
      default:
        f(c);
    }
  }

  void twoDecl(int c) {
    switch (c) {
      case 1:
        int y = 1, z = 2;
        f(y, z);
        break;
      default:
        z = 3;
        f(z);
    }
  }

  void qualifiedType(int c) {
    switch (c) {
      case 1:
        java.util.List<String> y = java.util.List.of();
        f(y);
        break;
      default:
        y = java.util.List.of("b");
        f(y);
    }
  }

  void dims(int c) {
    switch (c) {
      case 1:
        int y[] = {1};
        f(y);
        break;
      default:
        y = new int[0];
        f(y);
    }
  }

  void lineComment(int c) {
    switch (c) {
      case 1:
        int y = 1 // trailing
        ;
        f(y);
        break;
      default:
        y = 3;
        f(y);
    }
  }

  void foreignUse(int c) {
    switch (c) {
      case 1:
        int y = 1;
        f(y);
        break;
      default:
        Object o = new Object() {
          int y = 2;

          @Override
          public String toString() {
            return "" + y;
          }
        };
        f(o);
    }
  }

  void twoArguments(int c) {
    switch (c) {
      case 1:
        var y = new java.util.HashMap<String, Integer>();
        f(y);
        break;
      default:
        y = new java.util.HashMap<>();
        f(y);
    }
  }

  void longComment(int c) {
    switch (c) {
      case 1:
        int /* first
            second */ y = 1;
        f(y);
        break;
      default:
        y = 2;
        f(y);
    }
  }

  void blockScoped(int c) {
    int y = 0;
    switch (c) {
      case 1: {
        int z = 1;
        f(z);
        break;
      }
      default:
        f(y);
    }
  }
}
