package refactorswitch;

import java.util.ArrayList;

class ReviewCases {
  enum Color { RED, GREEN }
  static class Box<X> {}
  int f;

  void use(Object... o) {}

  int shadowedRead(int c) {
    int x = 0;
    switch (c) {
      case 1:
        x = new Object() {
          int x = 5;

          int g() {
            return x;
          }
        }.g();
        break;
      default:
        x = 2;
    }
    return x;
  }

  int shadowedReadArrow(int c) {
    int x = 0;
    switch (c) {
      case 1 -> x = new Object() { int g(int x) { return x; } }.g(1);
      default -> x = 2;
    }
    return x;
  }

  int twoLocals(int c) {
    int a = 0, b = 0;
    switch (c) {
      case 1:
        a = 1;
        break;
      default:
        b = 2;
    }
    return a + b;
  }

  int divideByZero(int c) {
    int x = 1 / 0;
    switch (c) {
      case 1:
        x = 1;
        break;
      default:
        x = 2;
    }
    return x;
  }

  int finalVarConstant(int c) {
    final var k = 1;
    int x = k;
    switch (c) {
      case 1:
        x = 1;
        break;
      default:
        x = 2;
    }
    return x;
  }

  int emptyStatementBefore(int c) {
    int x = 0;;
    switch (c) {
      case 1 -> x = 1;
      default -> x = 2;
    }
    return x;
  }

  void hoistMemberClass(int c) {
    switch (c) {
      case 1:
        var l = new Box<String>();
        use(l);
        break;
      default:
        l = new Box<>();
        use(l);
    }
  }

  void inheritedField(int c) {
    switch (c) {
      case 1:
        int modCount = 1;
        use(modCount);
        break;
      default:
        Object o = new ArrayList<String>() {
          @Override
          public int size() {
            return modCount;
          }
        };
        use(o);
    }
  }

  Color switchInitializer(int c) {
    Color x = switch (c) { case 1 -> Color.RED; default -> Color.GREEN; };
    switch (c) {
      case 1 -> x = Color.GREEN;
      default -> x = Color.RED;
    }
    return x;
  }

  int[] arrayDeclarator(int c) {
    int x[];
    switch (c) {
      case 1 -> x = new int[1];
      default -> x = new int[2];
    }
    return x;
  }

  void catchParameter(int c) {
    try {
      use(c);
    } catch (RuntimeException e) {
      switch (c) {
        case 1 -> e = new RuntimeException();
        default -> e = new IllegalStateException();
      }
      use(e);
    }
  }

  int fieldTargets(ReviewCases a, ReviewCases b, int c) {
    switch (c) {
      case 1 -> a.f = 1;
      default -> b.f = 2;
    }
    return a.f;
  }
}
