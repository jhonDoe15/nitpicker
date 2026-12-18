package kiln;

import static java.lang.Boolean.FALSE;
import static java.lang.Boolean.TRUE;

import java.util.List;

public class Flags {
    static boolean anyOn(List<String> values) {
        return values.stream().anyMatch(value -> TRUE.toString().equalsIgnoreCase(value));
    }

    static boolean off() {
        return FALSE.booleanValue();
    }

    static String spelled() {
        return Boolean.TRUE.toString();
    }

    static int code() {
        return TRUE.hashCode();
    }

    static boolean shadowed(Boolean TRUE) {
        return TRUE.booleanValue();
    }
}
