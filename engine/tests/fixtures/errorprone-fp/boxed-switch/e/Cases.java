package e;

class Cases {
  @SuppressWarnings("removal")
  boolean switched(int kind) {
    boolean same = false;
    switch (kind) {
      case 1:
        Integer a = 5;
        same = a == Integer.valueOf(5);
        break;
      default:
        a = new Integer(5);
    }
    return same;
  }
}
