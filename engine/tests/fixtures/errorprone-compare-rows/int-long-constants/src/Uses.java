package p;

class Uses {
  private final int blockSize = lib.Format.BLOCK;
  private final int local = 128;

  long a() {
    return 2 + (blockSize * 64) / Byte.SIZE;
  }

  long b() {
    return 2 + (local * 64) / Byte.SIZE;
  }
}
