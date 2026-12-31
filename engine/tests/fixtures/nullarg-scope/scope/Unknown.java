package scope;

public final class Unknown {
  private Unknown() {}

  public static void run(Missing missing) {
    missing.take(missing.value);
  }
}
