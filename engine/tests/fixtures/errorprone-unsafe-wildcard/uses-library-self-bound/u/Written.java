package u;
import java.util.*;
import lib6.*;
class Written {
  Cons<? super SubMarker<?, ?>> field;
  private Cons<? super SubMarker<?, ?>> make(String name) {
    return (value) -> {
      List<SubMarker<?, ?>> list = Collections.singletonList(value);
      Object o = Objects.requireNonNull(value);
    };
  }
  void use(List<Cons<? super SubMarker<?, ?>>> all) {
    run(make("a"));
    run(null);
    Cons<? super SubMarker<?, ?>> c = null;
    all.add(make("b"));
    all.add(null);
    Object o = Optional.ofNullable(field).orElse(null);
  }
  void run(Cons<? super SubMarker<?, ?>> consumer) {}
}
