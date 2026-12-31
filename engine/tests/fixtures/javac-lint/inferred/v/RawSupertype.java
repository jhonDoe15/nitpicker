package v;

import java.util.List;

class RawSupertype {
    static class Base<U> {
        void take(U value) {}
    }

    static class Stub<T> extends Base<List<?>> {}

    static <T> Stub<T> when(T value) {
        return null;
    }

    List<?> list() {
        return null;
    }

    void raw(List raw) {
        when(list()).take(raw);
    }
}
