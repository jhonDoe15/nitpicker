class Lits {
  boolean none(long timeoutMs) { if (timeoutMs == 0L) { return true; } return false; }
  boolean any(double rate) { if (rate > 0.0) { return true; } return false; }
  boolean one(long n) { if (n == 1L) { return true; } return false; }
  boolean two(int n) { if (n == 2) { return true; } return false; }
  boolean half(double n) { if (n == 2.5) { return true; } return false; }
  boolean many(long retries) { if (retries > 3L) { return true; } return false; }
  boolean hex(int n) { if (n == 0x10) { return true; } return false; }
}
