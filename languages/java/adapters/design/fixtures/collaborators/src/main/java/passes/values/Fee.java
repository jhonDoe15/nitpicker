package passes.values;

public class Fee extends Money {
  public boolean isWaived() {
    return isZero();
  }
}
