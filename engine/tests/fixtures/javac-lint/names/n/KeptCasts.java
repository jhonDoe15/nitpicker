package n;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.function.Supplier;

class KeptCasts {
    static <T extends List> T load() {
        return null;
    }

    static void take(List<String> value) {
    }

    static void any(List<String> value) {
    }

    static void any(Object value) {
    }

    static <Q> void open(List<Q> value) {
    }

    void redundant() {
        take((List) load());
        any((List) load());
        open((List) load());
        new ArrayList<>((List) load());
        Arrays.asList((List) load());
        Supplier<List<String>> later = () -> (List) load();
    }
}
