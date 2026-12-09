package pk;
import com.google.errorprone.annotations.*;
import java.util.*;
public class A<T> {
  @Immutable(containerOf="X") public interface G<X> { X get(); }
  @Immutable public interface H { }
  @Immutable public static abstract class Ab<X, Y> { }
  void m(List<String> ls) {
    Object a = new G<String>() { int q; public String get() { return null; } };
    Object b = new G<List<? extends Number>>() { int q; public List<? extends Number> get() { return null; } };
    Object c = new G<Map.Entry<String, T>>() { int q; public Map.Entry<String,T> get() { return null; } };
    Object d = new Ab<int[], String[]>() { int q; };
    Object e = new Ab<A<T>.Inner, A.Inner>() { int q; };
    Object f = new H() { int q; };
    Object g = new Ab<T, Object>() { T t; final T u = null; };
    Object h = new Ab<Object, Object>() { };
    class Loc<Z> implements G<Z> { int q; public Z get() { return null; } }
    Object i = new Loc<String>() { int r; };
  }
  class Inner { }
  class N2<Z> extends Ab<Z, T> { Z z; }
}
