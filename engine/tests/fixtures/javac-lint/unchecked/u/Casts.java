package u;
import java.util.*;
import java.io.Serializable;
public class Casts<T, N extends Number> {
    Object o; Serializable ser; List<String> ls; Collection<String> cs; List<?> lw; Map<String, ?> mw;
    T t; N n; Object[] arr; Comparable<String> cmp;
    void m() {
        Object a = (List<String>) o;
        a = (List<String>) lw;
        a = (Map<String, Integer>) mw;
        a = (T) o;
        a = (T) t;
        a = (N) o;
        a = (T[]) arr;
        a = (List<T>) o;
        a = (List<String>) ser;
        a = (Comparable<String>) "x";
        a = (Comparable<Integer>) ser;
        a = (Map.Entry<String, String>) o;
        a = (List<? extends Number>) o;
        a = (List<?>) o;
        a = (T)
            o;
        a = (T) this
            .o;
        a = (T) foo(
            1);
        a = (List<String>) (Object) ls;
        a = (List<String>) (o);
        String s = (String) (T) o;
        Runnable r = () -> { T q = (T) o; };
    }
    Object foo(int x) { return null; }
}
