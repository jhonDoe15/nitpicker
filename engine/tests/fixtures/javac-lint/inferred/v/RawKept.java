package v;

import java.util.List;

class RawKept {
    static class Base<U> {
        void take(U value) {}
    }

    static class Stub<T> extends Base<List<?>> {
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
        when(list()).take(raw);
        when(list()).all(raw, raw);
    }
}
