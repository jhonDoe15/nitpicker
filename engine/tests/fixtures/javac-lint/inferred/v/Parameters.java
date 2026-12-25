package v;

import java.util.List;
import java.util.Map;
import java.util.function.BiConsumer;
import java.util.function.Consumer;
import java.util.function.Function;
import lib.Gone;
import lib.Old;

class Parameters {
  void one(Consumer<Gone> taken) {}

  void two(BiConsumer<String, Gone> taken) {}

  void lists(Consumer<Map<Gone, List<Gone>>> taken) {}

  void arrays(Consumer<Gone[][]> taken) {}

  void inner(Consumer<Gone.In> taken) {}

  void nested(Consumer<Old.Nest> taken) {}

  void old(Consumer<Old> taken) {}

  void lower(Consumer<? super Gone> taken) {}

  void text(Consumer<String> taken) {}

  void calls(List<Gone> gone) {
    one(x -> {});
    one(
        (
            x) -> {});
    one((var x) -> {});
    one((Gone x) -> {});
    two((
        text,
        x) -> {});
    lists(x -> {});
    arrays(x -> {});
    inner(x -> {});
    nested(x -> {});
    old(x -> {});
    lower(x -> {});
    text(x -> {});
    gone.forEach(x -> {});
    gone.stream().filter(x -> true).forEach(x -> {});
    Function<Gone, Function<Gone, String>> chained = a -> b -> "";
  }

  @Deprecated
  void quiet() {
    old(x -> {});
    one(x -> {});
  }
}
