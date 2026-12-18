package lib;

import java.util.List;

public class Box<T> {
    @Deprecated
    public Box(T value) {}
    public Box() {}
    @Deprecated
    public T get() { return null; }
    @Deprecated
    public <R> List<R> map(java.util.function.Function<? super T, ? extends R> f) { return null; }
    @Deprecated
    public void put(java.util.Map.Entry<String, T> entry) {}
    public class Inner {
        @Deprecated
        public void poke() {}
    }
    @Deprecated
    public class OldInner {}
}
