package unresolved;

public final class OfOne {
  private OfOne() {}

  public static void run(Missing missing) {
    missing.box.of(missing.value);
  }
}
