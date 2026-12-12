package lib;

import org.jspecify.annotations.Nullable;

public final class Checks {
  @Contract("false, _ -> fail")
  public static void state(boolean holds, String message) {}

  @Contract("false, _ -> fail")
  public static void stateOf(boolean holds, Object... details) {}

  @Contract("true, _ -> fail")
  public static void refuse(boolean bad, String message) {}

  @Contract("null, _ -> fail")
  public static void notNull(@Nullable Object value, String message) {}

  @Contract("!null, _ -> fail")
  public static void isNull(@Nullable Object value, String message) {}

  @Contract("null, _ -> fail; _, null -> fail")
  public static void both(@Nullable Object first, @Nullable Object second) {}

  @Contract("_, null, _ -> fail")
  public static void middle(@Nullable Object first, @Nullable Object second, String message) {}

  @Contract("_ -> fail")
  public static void fail(String message) {}

  @Contract("-> fail")
  public static void stop() {}

  @Contract("false -> fail")
  public static void wrongCount(boolean holds, String message) {}

  @Contract("true, null -> fail")
  public static void when(boolean on, @Nullable Object value) {}

  @Contract("false, false -> fail")
  public static void either(boolean first, boolean second) {}

  @Contract("null -> false")
  public static boolean hasText(@Nullable String text) { return text != null; }

  @Contract("null -> true")
  public static boolean isEmpty(@Nullable String text) { return text == null; }

  @Contract("true -> true")
  public static boolean same(boolean value) { return value; }

  @Contract("false -> false")
  public static boolean kept(boolean value) { return value; }

  @Contract("!null -> false")
  public static boolean absent(@Nullable String text) { return text == null; }

  @Contract("null, _ -> false; _, null -> false")
  public static boolean equal(@Nullable String first, @Nullable String second) { return first != null && first.equals(second); }

  @Contract(" false , _ ->  fail ")
  public static void spaced(boolean holds, String message) {}

  @Contract("false, _ -> fail -> fail")
  public static void broken(boolean holds, String message) {}

  public static boolean ok(@Nullable Object value) { return value != null; }

  @Contract("true -> false")
  public static boolean flip(boolean value) { return !value; }

  @Contract("false -> true")
  public static boolean flop(boolean value) { return !value; }

  public static boolean plain(boolean value) { return value; }
}
