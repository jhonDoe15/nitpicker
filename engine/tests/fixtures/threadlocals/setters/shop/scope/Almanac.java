package shop.scope;

import java.util.ArrayList;
import java.util.List;

/** A per-request list that request code fills and nothing clears: jottings is reported. */
public class Almanac {
    private static final ThreadLocal<List<String>> jottings = new ThreadLocal<>();

    public static List<String> read() {
        List<String> found = jottings.get();
        return found == null ? List.of() : found;
    }

    public static void jot(String line) {
        List<String> found = jottings.get();
        if (found == null) {
            found = new ArrayList<>();
            jottings.set(found);
        }
        found.add(line);
    }
}
