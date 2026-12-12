package tu;

import java.net.URL;
import java.util.List;
import java.util.Map;
import java.util.function.Function;
import org.jspecify.annotations.Nullable;
import tu.marks.Both;
import tu.marks.Plain;
import tu.marks.Tag;

public class Overloads {
  void of(List<URL> urls, Function<String, @Nullable String> lookup) {}

  void of(Function<String, @Nullable String> lookup, List<URL> urls, int depth) {}

  void url(String path, Object @Nullable ... params) {}

  void url(Object @Nullable [] params, String path, int port) {}

  void spread(String path, @Nullable Object... params) {}

  void spread(@Nullable Object[] params, String path, int port) {}

  void arrays(String @Nullable [] cells, @Nullable String [] rows) {}

  void arrays(@Nullable String [] rows, String @Nullable [] cells, int width) {}

  void deep(String @Nullable [] @Tag("x") [] grid, int size) {}

  void deep(int size, String @Nullable [] @Tag("x") [] grid, long more) {}

  void qualified(java.util.@Nullable List<String> names, int size) {}

  void qualified(int size, java.util.@Nullable List<String> names, long more) {}

  void wild(List<? extends @Nullable Number> numbers, List<? super @Nullable Integer> sink) {}

  void wild(List<? super @Nullable Integer> sink, List<? extends @Nullable Number> numbers, int size) {}

  void nested(Map.@Nullable Entry<String, String> entry, int size) {}

  void nested(int size, Map.@Nullable Entry<String, String> entry, long more) {}

  void declared(@Nullable String name, @Both String other) {}

  void declared(@Both String other, @Nullable String name, int size) {}

  void args(@Tag(value = "a", rank = 2) String name, List<@Tag("b") String> rest) {}

  void args(List<@Tag("b") String> rest, @Tag(value = "a", rank = 2) String name, int size) {}

  void finals(final @Nullable String name, final @Plain List<String> rest) {}

  void finals(final @Plain List<String> rest, final @Nullable String name, int size) {}

  void typed(List<@Tag(rank = -1) String> rest, @Nullable Map<String, @Nullable List<@Nullable String>> map) {}

  void typed(@Nullable Map<String, @Nullable List<@Nullable String>> map, List<@Tag(rank = -1) String> rest, int x) {}

  void dims(String names @Nullable [], int size) {}

  void dims(int size, String names @Nullable [], long more) {}

  void hex(List<@Tag(rank = 0x10, size = 5L, names = {"a", "b"}) String> rest, int size) {}

  void hex(int size, List<@Tag(rank = 0x10, size = 5L, names = {"a", "b"}) String> rest, long more) {}

  void full(List<@tu.marks.Tag(kind = String.class, place = java.lang.annotation.ElementType.TYPE) String> rest, int size) {}

  void full(int size, List<@tu.marks.Tag(kind = String.class, place = java.lang.annotation.ElementType.TYPE) String> rest, long more) {}

  void many(List<@Nullable @Tag String> rest, int size) {}

  void many(int size, List<@Nullable @Tag String> rest, long more) {}

  void open(List<@Nullable ?> any, Map<@Tag("k") ? extends Number, @Nullable ? super Integer> map, int size) {}

  void open(int size, List<@Nullable ?> any, Map<@Tag("k") ? extends Number, @Nullable ? super Integer> map, long more) {}
}
