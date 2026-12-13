package s;
public class G<T> {
    public T[] generic;
    public Comparable<?>[] cmp = new Comparable<?>[1];
    void w(T t) { generic[0] = t; cmp[0] = "c"; }
}
