package m;

import java.util.List;

class When {
    record Pair(String left, Object right) {}

    int tested(Object value) {
        if (value instanceof String when) {
            return ((String) when).length();
        }
        return value instanceof final List<?> when && when.isEmpty() ? 1 : 0;
    }

    int chosen(Object value) {
        return switch (value) {
            case Pair(String left, Integer when) -> (Integer) when;
            case Integer when -> (Integer) when;
            default -> 0;
        };
    }
}
