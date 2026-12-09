package refactorswitch;

class AssignDeclared {
  enum Color { RED, GREEN }
  int field;
  static int f() { return 1; }
  static Color pick() { return Color.RED; }

  int combinable(int c) {
    int x;
    switch (c) {
      case 1:
        x = 1;
        break;
      default:
        x = 2;
    }
    return x;
  }

  int constantInit(int c) {
    int x = 0;
    switch (c) {
      case 1:
        x = 1;
        break;
      default:
        x = 2;
    }
    return x;
  }

  int callInit(int c) {
    int x = f();
    switch (c) {
      case 1:
        x = 1;
        break;
      default:
        x = 2;
    }
    return x;
  }

  int readInside(int c) {
    int x = 0;
    switch (c) {
      case 1:
        x += 1;
        break;
      default:
        x += 2;
    }
    return x;
  }

  int varSameLine(int c) {
    var x = 0; switch (c) {
      case 1:
        x = 1;
        break;
      default:
        x = 2;
    }
    return x;
  }

  int finalSameLine(int c) {
    final int x; switch (c) {
      case 1:
        x = 1;
        break;
      default:
        x = 2;
    }
    return x;
  }

  int annotatedSameLine(int c) {
    @SuppressWarnings("a") int x; switch (c) {
      case 1:
        x = 1;
        break;
      default:
        x = 2;
    }
    return x;
  }

  int twoDeclarators(int c) {
    int y, x;
    switch (c) {
      case 1:
        x = 1;
        break;
      default:
        x = 2;
    }
    return x;
  }

  void thisAndName(int c) {
    switch (c) {
      case 1:
        this.field = 1;
        break;
      default:
        field = 2;
    }
  }

  void nameAndThis(int c) {
    switch (c) {
      case 1:
        field = 1;
        break;
      default:
        this.field = 2;
    }
  }

  Color enumInit(int c) {
    Color k = pick();
    switch (c) {
      case 1:
        k = Color.RED;
        break;
      default:
        k = Color.GREEN;
    }
    return k;
  }

  Color enumConstantInit(int c) {
    Color k = Color.RED;
    switch (c) {
      case 1:
        k = Color.RED;
        break;
      default:
        k = Color.GREEN;
    }
    return k;
  }

  int enumCovered(Color c) {
    int x;
    switch (c) {
      case RED:
        x = 1;
        break;
      case GREEN:
        x = 2;
        break;
      default:
        x = 3;
    }
    return x;
  }

  int enumNoDefault(Color c) {
    int x = 0;
    switch (c) {
      case RED:
        x = 1;
        break;
      case GREEN:
        x = 2;
        break;
    }
    return x;
  }

  int inCase(int c, int d) {
    int x = 0;
    switch (d) {
      case 1:
        int y;
        switch (c) {
          case 1:
            y = 1;
            break;
          default:
            y = 2;
        }
        x = y;
        break;
      default:
        break;
    }
    return x;
  }

  int compoundOps(int c) {
    int x = 3;
    switch (c) {
      case 1:
        x >>>= 1;
        break;
      default:
        x >>>= 2;
    }
    return x;
  }

  void commentInDecl(int c) {
    int /* why */ x; switch (c) {
      case 1:
        x = 1;
        break;
      default:
        x = 2;
    }
    field = x;
  }
}
