package fp;

import java.lang.annotation.ElementType;
import java.lang.annotation.Target;

@Target(ElementType.PARAMETER)
@interface Bound {}

record Defaults(@Bound Integer size, @Bound Long seed, Double rate) {
  Defaults(Integer size, Long seed) {
    this(size, seed, null);
  }

  public Defaults {
    java.util.Objects.requireNonNull(size);
  }
}

record Explicit(@Bound Integer size, Long seed) {
  Explicit(Integer size, Long seed) {
    this.size = size;
    this.seed = seed;
  }
}

record Delegating(@Bound Integer size, Long seed) {
  Delegating(Integer size) {
    this(size, null);
  }
}

record Overloaded(@Bound Integer size, Long seed) {
  Overloaded(int size, Long seed) {
    this(Integer.valueOf(size), seed);
  }
}

record Varargs(@Bound int a, @Bound int... rest) {
  Varargs(int a, int... rest) {
    this.a = a;
    this.rest = rest;
  }

  Varargs(int a) {
    this(a, new int[0]);
  }
}

record Spelled(@Bound Integer size) {
  Spelled(java.lang.Integer size) {
    this.size = size;
  }
}

record QualifiedVarargs(@Bound String... names) {
  QualifiedVarargs(java.lang.String... names) {
    this.names = names;
  }

  QualifiedVarargs(Integer... names) {
    this(new String[names.length]);
  }
}
