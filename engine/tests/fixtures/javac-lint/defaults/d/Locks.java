package d;

import java.time.LocalDate;
import java.util.List;
import java.util.Optional;

public class Locks<T> {
    private final Object guard = new Object();
    private final Integer count = 1;

    void run(T value, Optional<String> maybe, List<String> list, LocalDate day) {
        synchronized (guard) {}
        synchronized (count) {}
        synchronized (maybe) {}
        synchronized (list) {}
        synchronized (value) {}
        synchronized (day) {}
        synchronized (this) {}
        synchronized (Locks.class) {}
        synchronized (Boolean.TRUE) {}
    }

    /** @deprecated */
    @Deprecated
    void annotated() {}

    /** @deprecated */
    @java.lang.Deprecated
    void qualified() {}

    strictfp static class Inner {
        strictfp double half(double value) { return value / 2; }
    }
}
