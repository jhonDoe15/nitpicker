package r;

import java.util.List;
import java.util.Map;

public class BoundCasts<E> {
    <X, T extends List<X>> X argument(T item) {
        return (X) item.get(0);
    }

    <T extends Map<String, E>> E value(T item) {
        return (E) item.get("a");
    }
}
