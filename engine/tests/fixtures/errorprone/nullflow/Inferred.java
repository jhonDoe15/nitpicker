package nullflow;

import java.util.ArrayList;
import java.util.Collections;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.Optional;
import java.util.function.Function;
import java.util.function.Supplier;

/** ReferenceEquality and BadInstanceof on values whose nullness comes from calls with inferred generic results. */
class Inferred {
  Map<String, Inferred> byName = new HashMap<>();

  @Override
  public boolean equals(Object o) {
    return o instanceof Inferred;
  }

  @Override
  public int hashCode() {
    return 1;
  }

  boolean required(Inferred a, Inferred b) {
    Inferred checked = Objects.requireNonNull(a);
    return checked == b;
  }

  boolean defaulted(Inferred a, Inferred b) {
    Inferred chosen = Objects.requireNonNullElse(a, b);
    return chosen == b;
  }

  boolean fromMap(String key, Inferred b) {
    Inferred found = byName.get(key);
    return found == b;
  }

  boolean fromList(List<Inferred> all, Inferred b) {
    return all.get(0) == b;
  }

  boolean single(Inferred b) {
    List<Inferred> one = Collections.singletonList(b);
    return one.get(0) == b;
  }

  boolean varCall(Inferred a, Inferred b) {
    var kept = Objects.requireNonNull(a);
    return kept == b;
  }

  boolean assigned(Inferred a, Inferred b) {
    Inferred kept;
    kept = Objects.requireNonNull(a);
    return kept == b;
  }

  Inferred returned(Inferred a) {
    return Objects.requireNonNull(a);
  }

  boolean viaReturn(Inferred a, Inferred b) {
    return returned(a) == b;
  }

  boolean lambdaBody(Inferred a, Inferred b) {
    Supplier<Inferred> made = () -> Objects.requireNonNull(a);
    return made.get() == b;
  }

  boolean mapped(Optional<Inferred> maybe, Function<Inferred, Inferred> f, Inferred b) {
    return maybe.map(f).orElse(b) == b;
  }

  boolean created(Inferred a, Inferred b) {
    List<Inferred> copy = new ArrayList<>(Collections.singletonList(a));
    return copy.get(0) == b;
  }

  boolean instance(Inferred a) {
    return Objects.requireNonNull(a) instanceof Object;
  }

  boolean instanceFromMap(String key) {
    return byName.get(key) instanceof Object;
  }

  boolean ternaryBoxed(boolean flag, Integer boxed, Integer other) {
    Integer chosen = flag ? boxed : 0;
    return chosen == other;
  }

  boolean ternaryReference(boolean flag, Integer boxed, Integer other) {
    Integer chosen = flag ? boxed : null;
    return chosen == other;
  }

  boolean locked(Inferred a, Inferred b) {
    synchronized (a) {
      return a == b;
    }
  }

  boolean castArray(Object[] values, Inferred b) {
    Inferred[] typed = (Inferred[]) values;
    return typed[0] == b;
  }
}
