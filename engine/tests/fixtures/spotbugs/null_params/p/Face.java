package p;
public interface Face {
    void run(Object o);
    static void make(Object o) { o.hashCode(); }
    default void dflt(Object o) { o.hashCode(); }
}
