package inla;

import com.google.errorprone.annotations.InlineMe;
import com.google.errorprone.annotations.InlineMeValidationDisabled;

public class Api {
  @InlineMe(replacement = "this.fresh()")
  @Deprecated
  public Api stale() {
    return fresh();
  }

  public Api fresh() {
    return this;
  }

  @InlineMe(replacement = "this")
  public Api self() {
    return this;
  }

  @InlineMe(replacement = "Api.make(a + b)", imports = "inla.Api")
  public static Api old(int a, int b) {
    return Api.make(a + b);
  }

  public static Api make(int x) {
    return new Api();
  }

  @InlineMe(replacement = "a * b")
  public static int times(int a, int b) {
    return a * b;
  }

  @InlineMe(replacement = "-a")
  public static int negate(int a) {
    return -a;
  }

  @InlineMe(replacement = "a ? b : c")
  public static int pick(boolean a, int b, int c) {
    return a ? b : c;
  }

  @InlineMe(replacement = "this.join(\", \", parts)")
  public String all(String... parts) {
    return join(", ", parts);
  }

  public String join(String sep, String... parts) {
    return String.join(sep, parts);
  }

  @InlineMe(replacement = "Helper.go(parts)", imports = "inlb.Helper")
  public static void spread(String first, String... parts) {}

  @InlineMe(replacement = "Helper.size(xs)", imports = "inlb.Helper")
  public static int count(java.util.List<String> xs) {
    return xs.size();
  }

  @InlineMe(replacement = "sqrt(x)", staticImports = "java.lang.Math.sqrt")
  public static double root(double x) {
    return Math.sqrt(x);
  }

  @InlineMeValidationDisabled("keeps the old behaviour")
  @InlineMe(replacement = "this.fresh()")
  public Api legacy() {
    return null;
  }

  @InlineMe(replacement = "new Api()")
  public Api(String unused) {}

  public Api() {}

  @InlineMe(replacement = "this.fresh()")
  public Api blank() {
    return fresh();
  }

  @InlineMe(replacement = "(x)")
  public static int wrap(int x) {
    return (x);
  }

  @InlineMe(replacement = "x++")
  public static int bump(int x) {
    return x++;
  }

  public static class Nested {
    @InlineMe(replacement = "this.toString()")
    @Deprecated
    public String name() {
      return toString();
    }
  }
}
