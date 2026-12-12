package tu;

import java.time.Period;
import java.util.List;
import java.util.Map;
import java.util.function.Function;
import org.jspecify.annotations.Nullable;
import tu.marks.Both;
import tu.marks.Plain;
import tu.marks.Tag;

public enum Units {
  DAYS;

  private final @Nullable Function<Period, Integer> declared = null;

  private final java.util.function.@Nullable Function<Period, Integer> qualified = null;

  private final Function<@Nullable String, String> argument = null;

  private final @Nullable String[] elements = null;

  private final String @Nullable [] array = null;

  private final List<@Nullable String> list = null;

  private final Map.@Nullable Entry<String, String> entry = null;

  private final @Both Function<String, String> both = null;

  private final @Tag(size = 5, rank = -2) Function<String, String> sized = null;

  private final @Tag(size = -5) Function<String, String> negative = null;

  private final @Tag("x") Function<String, String> tagged = null;

  private final @Tag(value = "y", rank = 3) Function<String, String> ranked = null;

  private final List<? extends @Nullable Number> wild = null;

  private final @Nullable Runnable @Nullable [] @Tag [] grid = null;

  private final Map<String, @Nullable List<@Nullable String>> map = null;

  private final @Nullable Inner inner = null;

  private final Units.@Nullable Inner qualifiedInner = null;

  private final @Nullable @Tag Function<String, String> many = null;

  private final @Tag(rank = 0x10, size = -5L, names = "solo") Function<String, String> folded = null;

  private final @Tag(rank = -2147483648, names = {"a", "b"}) Function<String, String> lowest = null;

  private final @Tag(kind = String.class, place = java.lang.annotation.ElementType.TYPE) Function<String, String> kinds = null;

  private final String dims @Nullable [] = null;

  private final @Plain @Nullable Function<String, String> plain = null;

  static class Inner {
    int count;
  }
}
