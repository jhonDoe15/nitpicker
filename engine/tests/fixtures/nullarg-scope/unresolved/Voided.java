package unresolved;

public final class Voided {
  private Voided() {}

  public static void run(Missing missing, Void nothing) {
    missing.take(missing.value);
  }
}
