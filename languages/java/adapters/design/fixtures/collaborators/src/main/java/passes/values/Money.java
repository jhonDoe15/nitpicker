package passes.values;

public class Money {
  private long cents;

  public boolean isZero() {
    return cents == 0;
  }

  @Override
  public boolean equals(Object other) {
    return other instanceof Money money && money.cents == cents;
  }

  @Override
  public int hashCode() {
    return Long.hashCode(cents);
  }
}
