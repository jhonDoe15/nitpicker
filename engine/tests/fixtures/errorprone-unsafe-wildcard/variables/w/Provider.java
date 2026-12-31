package w;

public interface Provider<S extends Provider<S>> {
    static <T extends Provider<? super T>> T get(Class<T> type) {
        return null;
    }
}
