package w; public class Holder<T> { public T val; public void put(T t) {} public T get() { return val; } public static <X> X id(X x) { return x; } }
