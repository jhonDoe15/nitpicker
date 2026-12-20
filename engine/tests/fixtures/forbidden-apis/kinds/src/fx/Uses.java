package fx;
import java.util.*;
import de.thetaphi.forbiddenapis.SuppressForbidden;
@Marker
public class Uses extends Vector<String> implements Runnable {
  @Marker String f;
  @Hidden String g;
  @TypeMark String h;
  List<@TypeMark String> typed;
  @Marker Uses(@Marker int a) {}
  Uses() {}
  @Marker void m(@Marker String p, @Hidden String q) {}
  @TypeMark String tm(@TypeMark String p) { return p; }
  public void run() {
    System.out.println("x");
    System.err.print("y");
    add("a");
    this.addElement("b");
    Object o = Collections.EMPTY_LIST;
    Object s = Child.CONST;
    Object t = new Child2().CONST;
    String str = "x".toLowerCase();
    java.io.File.separator.length();
    new Vector<String>().size();
    Object x = (@TypeMark String) "a";
  }
  interface HasConst { String CONST = new String("c"); }
  static class Child implements HasConst {}
  static class Child2 extends Child implements HasConst {}
  void mh(java.lang.invoke.MethodHandle mh) throws Throwable { mh.invokeExact("x"); mh.invoke(1); }
  @Deprecated @Marker void depm() {}
  @Deprecated static class DepClass {}
  record Rec(@Marker String a, @TypeMark String b) {}
  @FunctionalInterface interface Fn { void f(); }
  @SafeVarargs static <T> void va(T... t) {}
  Runnable lam() { return () -> System.out.println("lam"); }
  void lines() {
    java.util.function.Supplier<String> s1 = String::new;
    java.util.function.Function<Object, String> s2 = String::valueOf;
    java.util.function.Supplier<Vector<String>> s3 = Vector::new;
  }
  @SuppressForbidden void sup() { System.out.println("suppressed"); }
}
