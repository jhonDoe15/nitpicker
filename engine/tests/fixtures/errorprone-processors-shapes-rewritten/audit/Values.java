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
    @Mark("b")
    int field;
  }

  static class ChangedMethod {
    @Mark(value = "a", codes = {1, 3})
    void run() {}
  }

  static class Counted {
    @Dup("a")
    @Dup("b")
    @Dup("c")
    void run() {}
  }

  static class Lost {
    void run() {}
  }

  static class Parameters {
    void take(@Mark("b") String value) {}
  }

  static class ParameterAdded {
    void take(@Mark String value) {}
  }

  static class ParameterLost {
    void take(String value) {}
  }

  static class Typed {
    String name() {
      return "";
    }
  }

  static class TypedAdded {
    @Use String name() {
      return "";
    }
  }

  static class Cached {
    transient int cache;
  }

  static class Throwing {
    void run() throws java.io.IOException {}
  }

  static class Text {
    static final String CS = "b";
  }

  static class Number {
    static final int N = 2;
  }

  static class Named {
    @ext.Flag
    @ext2.Flag
    void run() {}
  }
}
