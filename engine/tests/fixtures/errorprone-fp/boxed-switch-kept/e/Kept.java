package e;

class Kept {
  boolean kept(int kind) {
    boolean same = false;
    switch (kind) {
      case 1:
        Integer b = 5;
        same = b == Integer.valueOf(5);
        break;
      default:
        same = false;
    }
    return same;
  }
}
