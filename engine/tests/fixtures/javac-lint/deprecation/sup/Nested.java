package sup;

import java.lang.annotation.ElementType;
import java.lang.annotation.Target;

class Nested {
  @Target(ElementType.TYPE_USE)
  @interface Note {}
  static class Holder {
    @Deprecated(forRemoval = true)
    static class In<T> {}
  }
  static class A extends Holder.In<String> {}
  static class B extends sup.Nested.Holder.In<String> {}
  static class C extends @Note Old<String> {}
  static class D implements @Note Past<String> {}
}
