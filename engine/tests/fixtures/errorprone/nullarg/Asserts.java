package nullarg;

/** Any method named assertThrows marks the call inside it as expected to fail. */
public final class Asserts {
  private Asserts() {}

  public static <T extends Throwable> void assertThrows(Class<T> type, Runnable action) {}

  public static void assertThrows(Runnable action) {}
}
