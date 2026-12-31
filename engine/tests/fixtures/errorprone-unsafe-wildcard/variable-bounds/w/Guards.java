package w;

public class Guards<O extends Object, B extends Number & Runnable> {
    interface Sink<T extends Number> {}

    static class Own<T extends Own<? super T>> {}

    Sink<? super O> unbounded;
    Sink<? super B> several;
}
