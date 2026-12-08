package nullarg;

import com.google.common.base.Strings;
import com.google.common.nullargstub.Guava;
import com.google.common.nullargstub.Loose;
import java.util.Optional;
import java.util.concurrent.Callable;
import org.mockito.ArgumentCaptor;

/** Each form of a definitely-null argument, and the near misses. */
public class Forms {
  private String field;

  void literal() {
    Guava.take(null);
  }

  void parenthesised() {
    Guava.take((null));
  }

  void cast() {
    Guava.take((String) null);
  }

  void ternaryTrue(boolean c) {
    Guava.take(c ? null : "x");
  }

  void ternaryFalse(boolean c) {
    Guava.take(c ? "x" : null);
  }

  void ternaryNested(boolean c, boolean d) {
    Guava.take(c ? "x" : d ? null : "y");
  }

  void ternaryXIfXIsNull(String x) {
    Guava.take(x == null ? x : "y");
  }

  void ternaryXIfXIsNotNull(String x) {
    Guava.take(x != null ? "y" : x);
  }

  void ternaryOtherName(String x, String y) {
    Guava.take(x == null ? y : "y");
  }

  void ternaryParenthesisedName(String x) {
    Guava.take(x == null ? (x) : "y");
  }

  void ternaryField() {
    Guava.take(this.field == null ? this.field : "y");
  }

  void ternaryNullOnTheLeft(String x) {
    Guava.take(null == x ? x : "y");
  }

  void ternaryParenthesisedCondition(String x) {
    Guava.take((x == null) ? x : "y");
  }

  void assignment() {
    String s;
    Guava.take(s = null);
  }

  void compoundAssignment() {
    String s = "";
    Guava.take(s += null);
  }

  void switchArrow(int k) {
    Guava.take(switch (k) {
      case 1 -> null;
      default -> "x";
    });
  }

  void switchBlock(int k) {
    Guava.take(switch (k) {
      case 1 -> {
        yield null;
      }
      default -> "x";
    });
  }

  void switchOld(int k) {
    Guava.take(switch (k) {
      case 1:
        yield null;
      default:
        yield "x";
    });
  }

  void switchNoNull(int k) {
    Guava.take(switch (k) {
      case 1 -> "a";
      default -> "x";
    });
  }

  void switchNested(int k, boolean c) {
    Guava.take(switch (k) {
      case 1 -> c ? null : "a";
      default -> "x";
    });
  }

  void knownNullLocal() {
    String s = null;
    Guava.take(s);
  }

  void voidValue(Void v) {
    Guava.takeObject(v);
  }

  void voidCall(Callable<Void> c) throws Exception {
    Guava.takeObject(c.call());
  }

  void voidField(Holder holder) {
    Guava.takeObject(holder.nothing);
  }

  void voidCast(Object o) {
    Guava.takeObject((Void) o);
  }

  void otherType(Callable<String> c) throws Exception {
    Guava.takeObject(c.call());
  }

  void emptyToNull() {
    Guava.take(Strings.emptyToNull(""));
  }

  void orNull(com.google.common.base.Optional<String> o) {
    Guava.take(o.orNull());
  }

  void orElseNull(Optional<String> o) {
    Guava.take(o.orElse(null));
  }

  void orElseValue(Optional<String> o) {
    Guava.take(o.orElse(""));
  }

  void optionalOf() {
    Optional.of(null);
  }

  void captorForClass() {
    ArgumentCaptor.forClass(null);
  }

  void captorOther() {
    ArgumentCaptor.other(null);
  }

  void nullable() {
    Guava.takeNullable(null);
    Guava.takeJavaxNullable(null);
    Guava.takeCheckForNull(null);
    Guava.takeGenericNullable(null);
  }

  void twoParameters() {
    Guava.takeTwo(null, null);
  }

  void threeParameters(boolean c) {
    Guava.takeMany(null, "b", c ? null : "c");
  }

  void varargs() {
    Guava.takeVarargs(null, null);
  }

  void primitive(boolean c) {
    Guava.takePrimitive(c ? null : 1);
  }

  void generic() {
    Guava.takeGeneric(null);
  }

  void arrays() {
    Guava.takeArray(null);
    Guava.takeNullableArray(null);
  }

  void unmarkedMethod() {
    Guava.takeUnmarked(null);
  }

  void unmarkedClass() {
    Loose.take(null);
  }

  void ownMarkedClass() {
    Mine.take(null);
  }

  void constructor() {
    new Guava.Nested(null);
  }

  void innerConstructor(Guava g) {
    g.new Inner(null);
  }

  void record() {
    new Guava.Pair(null, null);
  }

  void notNull() {
    Guava.take("x");
  }

  void notAnArgument() {
    Guava.take(null == null ? "a" : "b");
  }

  void lambdaArgument() {
    Guava.Callback callback = value -> Guava.take(value);
    callback.call(null);
  }

  static class Holder {
    Void nothing;
  }

  static class Child extends Guava.Nested {
    Child() {
      super(null);
    }

    Child(int i) {
      this();
    }
  }

  static class Local {
    void local() {
      class Inside {
        Inside(String s) {}
      }
      new Inside(null);
    }
  }
}
