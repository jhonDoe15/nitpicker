package refactorswitch;

class NullCases {
  enum Color { RED, GREEN }
  void f(Object o) {}

  int nullCase(String s) {
    switch (s) {
      case null:
        return 0;
      case "a":
        return 1;
      default:
        return 2;
    }
  }

  void nullDefault(String s) {
    switch (s) {
      case "a":
        f(1);
        break;
      case null, default:
        f(2);
    }
  }

  void nullGrouped(String s) {
    switch (s) {
      case "a":
      case null:
        f(1);
        break;
      default:
        f(2);
    }
  }

  void nullThenDefault(String s) {
    switch (s) {
      case "a":
        f(1);
        break;
      case null:
      default:
        f(2);
    }
  }

  void nullThenOther(String s) {
    switch (s) {
      case null:
      case "a":
        f(1);
        break;
      default:
        f(2);
    }
  }

  String pattern(Object o) {
    switch (o) {
      case String t:
        return t;
      case Integer i when i > 0:
        return "p";
      default:
        return "x";
    }
  }

  void patternAssign(Object o) {
    String r;
    switch (o) {
      case String t:
        r = t;
        break;
      default:
        r = "x";
    }
    f(r);
  }

  int enumReturn(Color c) {
    switch (c) {
      case RED:
        return 1;
      case GREEN:
        return 2;
      default:
        return 3;
    }
  }

  int enumReturnNoDefault(Color c) {
    switch (c) {
      case RED:
        return 1;
      case GREEN:
        return 2;
    }
    return 0;
  }

  int enumNullDefault(Color c) {
    switch (c) {
      case RED:
        return 1;
      case GREEN:
        return 2;
      case null, default:
        return 3;
    }
  }

  int returnVoidFirst(int c) {
    switch (c) {
      case 1:
        f(1);
        return 2;
      default:
        throw new IllegalStateException();
    }
  }

  int qualifiedEnum(Color c) {
    switch (c) {
      case Color.RED:
        return 1;
      case Color.GREEN:
        return 2;
      default:
        return 3;
    }
  }

  void blockCommentLine(int c) {
    switch (c) { /* lead */
      case 1:
        f(1);
        break;
      default:
        f(2);
    }
  }
}
