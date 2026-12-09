import com.google.errorprone.annotations.*;
import java.util.*;
public class A<T> {
  @Immutable(containerOf="X") interface G<X> { }
  @Immutable interface H<X> { }
  <U> void m() {
    Object a = new G<T>() { int q; };
    Object b = new G<U>() { int q; };
    Object c = new H<T>() { int q; };
    Object d = new H<List<T>>() { int q; };
    Object e = new H<List<?>>() { int q; };
    Object f = new H<List<? extends Number>>() { int q; };
    Object g = new H<Map<String, String>>() { int q; };
    Object h = new H<String>() { int q; };
    Object i = new H<int[]>() { int q; };
  }
}
