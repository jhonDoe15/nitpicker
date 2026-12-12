package r;

import java.util.List;
import java.util.function.Supplier;

public class Handed {
    static class Base {
        Base(List<String>... parts) {
        }
    }

    static class Implicit extends Base {
    }

    enum Kind {
        PLAIN;

        Kind(List<String>... parts) {
        }
    }

    List<String> parenthesized(List raw) {
        return (raw);
    }

    List<String> rule(List raw, int i) {
        return switch (i) {
            case 1 -> raw;
            default -> null;
        };
    }

    Supplier<List<String>> lambda(List raw) {
        return () -> raw;
    }

    void elements(List[] raws) {
        for (List<String> each : raws) {
            each.size();
        }
    }

    <T> T erased(List<T> items) {
        return (T) items.get(0);
    }
}
