package v;

import java.util.List;

class RawSpread {
    static class Stub<T> {
        @SafeVarargs
        final void all(T... values) {}
    }

    static <T> Stub<T> when(T value) {
        return null;
    }

    List<?> list() {
        return null;
    }

    void raw(List raw) {
        when(list()).all(raw, raw);
    }
}
