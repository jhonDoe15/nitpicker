package w;

public interface Sink<T extends Number> {
    void take(T value);
}
