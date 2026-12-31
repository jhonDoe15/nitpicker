package unresolved;

public final class Nulled {
  private Nulled() {}

  public static void run(Missing missing) {
    missing.take(null);
  }
}
