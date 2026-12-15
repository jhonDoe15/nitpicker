package shop.scope;

import java.util.HashMap;
import java.util.Map;

/** A per-request map that request code fills and nothing clears: tally is reported. */
public class Orchard {
    private static final ThreadLocal<Map<String, Integer>> tally = new ThreadLocal<>();

    public static void pick(String tree) {
        Map<String, Integer> counts = tally.get();
        if (counts == null) {
            counts = new HashMap<>();
            tally.set(counts);
        }
        counts.merge(tree, 1, Integer::sum);
    }
}
