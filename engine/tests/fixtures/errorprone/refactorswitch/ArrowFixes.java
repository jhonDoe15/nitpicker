package refactorswitch;

class ArrowFixes {
  enum Color { RED, GREEN }
  static Color pick() { return Color.RED; }
  int field;

  Color enumInit(int c) {
    Color k = pick();
    switch (c) {
      case 1 -> k = Color.RED;
      default -> k = Color.GREEN;
    }
    return k;
  }

  int callInit(int c) {
    int k = c + field;
    switch (c) {
      case 1 -> k = 1;
      default -> k = 2;
    }
    return k;
  }

  int varSameLine(int c) {
    var k = 0; switch (c) {
      case 1 -> k = 1;
      default -> k = 2;
    }
    return k;
  }

  int finalSameLine(int c) {
    final int k; switch (c) {
      case 1 -> k = 1;
      default -> k = 2;
    }
    return k;
  }

  void thisAndName(int c) {
    switch (c) {
      case 1 -> this.field = 1;
      default -> field = 2;
    }
  }

  void nameAndThis(int c) {
    switch (c) {
      case 1 -> field = 1;
      default -> this.field = 2;
    }
  }

  int oneLine(int c) {
    switch (c) { case 1 -> { return 1; } default -> { return 2; } }
  }

  int covered(Color c) {
    int k;
    switch (c) {
      case RED -> k = 1;
      case GREEN -> k = 2;
      default -> k = 3;
    }
    return k;
  }

  int returnCovered(Color c) {
    switch (c) {
      case RED -> { return 1; }
      case GREEN -> { return 2; }
      default -> { return 3; }
    }
  }

  int nullDefault(Color c) {
    switch (c) {
      case RED -> { return 1; }
      case GREEN -> { return 2; }
      case null, default -> { return 3; }
    }
  }

  int oneLineAssign(int c) {
    int k;
    switch (c) { case 1 -> k = 1; default -> k = /* two */ 2; }
    return k;
  }

  int oneLineYield(int c) {
    switch (c) { case 1 -> { field++; return 1; } default -> { return 2; } }
  }

  int oneLineCovered(Color c) {
    switch (c) { case RED -> { return 1; } case GREEN -> { return 2; } default -> { return 3; } }
  }

  int oneLineNull(Color c) {
    switch (c) { case RED -> { return 1; } case GREEN -> { return 2; } case null, default -> { /* x */ return 3; } }
  }

  void oneLineThrow(int c) {
    switch (c) { case 1 -> field = 1; default -> throw new IllegalStateException(); }
  }

  int nested(int c) {
    switch (c) {
      case 1 -> {
        {
          field++;
          return 1;
        }
      }
      default -> {
        return 2;
      }
    }
  }

  int lambdaReturn(int c) {
    switch (c) { case 1 -> { Runnable r = () -> { return; }; r.run(); return 1; } default -> { return 2; } }
  }
}
