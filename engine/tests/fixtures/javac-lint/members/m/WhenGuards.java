package m;

class WhenGuards {
    record Pair(String left, Object right) {}

    int chosen(Object value) {
        return switch (value) {
            case String when when !when.isEmpty() -> ((String) when).length();
            case Pair(String when, Object other) when when.isEmpty() -> ((String) when).length();
            default -> 0;
        };
    }

    int guarded(Object value, Boolean when) {
        return switch (value) {
            case String text when when -> ((String) text).length();
            case Long number when (number > 1) -> 1;
            default -> 0;
        };
    }
}
