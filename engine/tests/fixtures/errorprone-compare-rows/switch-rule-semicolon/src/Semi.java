package p;

class Semi {
  enum Kind { A, B }

  boolean a(Kind kind, int x) {
    return switch (kind) {
      case A -> true;
      case B -> switch (x) {
        case 1 -> false;
        default -> true;
      };
    };
  }

  void b(int x) {
    switch (x) {
      case 1 -> {}
      default -> {}
    }
    ;
  }
}
