package shop.scope;

import java.util.HashMap;
import java.util.Map;

/** A per-request map that request code fills and nothing clears: values is reported. */
public class Values {
    private static final ThreadLocal<Map<String, Object>> values = new ThreadLocal<>();

    public static Object value(String key) {
        return values.get() == null ? null : values.get().get(key);
    }

    public static void put(String key, Object value) {
        if (values.get() == null) {
            values.set(new HashMap<>());
        }
        values.get().put(key, value);
    }
}
