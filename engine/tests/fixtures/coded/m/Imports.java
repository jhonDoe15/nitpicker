package m;

import java.io.File;
import java.io.IOException;
import java.io.Serializable;
import java.lang.String;
import java.lang.Thread;
import java.util.List;
import java.util.List;
import java.util.Map;
import java.util.concurrent.*;
import java.util.function.*;
import java.nio.charset.*;
import m.Helper;
import m.*;
import static java.lang.Math.max;
import static java.lang.Math.min;
import static java.util.Collections.*;
import static java.util.Objects.*;
import static java.nio.charset.StandardCharsets.UTF_8;
import static java.util.concurrent.TimeUnit.SECONDS;
import static java.time.temporal.ChronoUnit.*;

/**
 * Reads {@link Map} and {@link Executor#execute(Runnable)}.
 *
 * @see Serializable
 * @throws IOException never
 */
public class Imports {
    private List<String> names;
    private final Function<String, Integer> length = String::length;

    int biggest(int a, int b) {
        return max(a, b);
    }

    Object empty() {
        return emptyList();
    }

    long timeout() {
        return SECONDS.toMillis(1);
    }

    String encode(String text) {
        return new String(text.getBytes(UTF_8), UTF_8);
    }

    int kind(java.util.concurrent.TimeUnit unit) {
        switch (unit) {
            case SECONDS:
                return 1;
            default:
                return 0;
        }
    }
}
