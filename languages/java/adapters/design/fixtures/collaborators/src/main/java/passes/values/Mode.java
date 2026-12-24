package passes.values;

public enum Mode {
  FAST,
  SLOW;

  public boolean isQuick() {
    return this == FAST;
  }
}
