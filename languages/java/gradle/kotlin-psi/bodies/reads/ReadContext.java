package nitpicker.kotlinpsi.bodies.reads;

import static nitpicker.kotlinpsi.syntax.Psi.m;

import java.util.List;
import java.util.Map;
import java.util.stream.Stream;
import nitpicker.kotlinpsi.syntax.Nullable;

record ReadContext(List<String> calls, List<String> prefixes) {
  static final ReadContext EMPTY = new ReadContext(List.of(), List.of());

  ReadContext call(@Nullable String name) {
    return new ReadContext(with(calls, name == null ? "" : name), prefixes);
  }

  ReadContext prefix(String text) {
    return text.isEmpty() ? this : new ReadContext(calls, with(prefixes, text));
  }

  Map<String, Object> read(@Nullable String name, @Nullable String member) {
    return m(
        "name",
        name,
        "member",
        member,
        "calls",
        calls.isEmpty() ? null : calls,
        "prefixes",
        prefixes.isEmpty() ? null : prefixes);
  }

  private static List<String> with(List<String> texts, String text) {
    return Stream.concat(texts.stream(), Stream.of(text)).toList();
  }
}
