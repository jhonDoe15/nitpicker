package audit;

import ext.*;
import java.lang.annotation.ElementType;
import java.lang.annotation.Repeatable;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;
import java.lang.annotation.Target;

public class Values {
  @Retention(RetentionPolicy.RUNTIME)
  @interface Mark {
    String value() default "";

    int[] codes() default {};
  }

  @Retention(RetentionPolicy.RUNTIME)
  @Repeatable(Dups.class)
  @interface Dup {
    String value();
  }

  @Retention(RetentionPolicy.RUNTIME)
  @interface Dups {
    Dup[] value();
  }

  @Retention(RetentionPolicy.SOURCE)
  @interface Gone {}

  @Retention(RetentionPolicy.RUNTIME)
  @Target(ElementType.TYPE_USE)
  @interface Use {}

  static class Same {
    @Mark(value = "x", codes = {1, 2})
    transient int cache;

    static final String CS = "a";
    static final long BIG = 0xFFFFFFFFL;

    @Dup("a")
    @Dup("b")
    void run(@Mark("p") String first, int second) throws java.io.IOException {}

    @Use String name() {
      return "";
    }

    @Gone
    void gone() {}
  }

  static class Changed {
    @Mark("a")
    int field;
  }

  static class ChangedMethod {
    @Mark(value = "a", codes = {1, 2})
    void run() {}
  }

  static class Counted {
    @Dup("a")
    @Dup("b")
    void run() {}
  }

  static class Lost {
    @Mark
    void run() {}
  }

  static class Parameters {
    void take(@Mark("a") String value) {}
  }

  static class ParameterAdded {
    void take(String value) {}
  }

  static class ParameterLost {
    void take(@Mark String value) {}
  }

  static class Typed {
    @Use String name() {
      return "";
    }
  }

  static class TypedAdded {
    String name() {
      return "";
    }
  }

  static class Cached {
    int cache;
  }

  static class Throwing {
    void run() {}
  }

  static class Text {
    static final String CS = "a";
  }

  static class Number {
    static final int N = 1;
  }

  static class Named {
    @Flag
    void run() {}
  }
}
