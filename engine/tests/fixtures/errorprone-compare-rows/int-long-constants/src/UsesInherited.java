package p;

class UsesInherited extends lib.Base {
  private final int local = 128;
  static final int STATIC = 128;

  long a() {
    return 2 + (size * 64) / Byte.SIZE;
  }

  long b(UsesInherited other) {
    return 2 + (other.local * 64) / Byte.SIZE;
  }

  long c() {
    return 2 + (this.local * 64) / Byte.SIZE;
  }

  long d(UsesInherited other) {
    return 2 + (other.STATIC * 64) / Byte.SIZE;
  }
}
