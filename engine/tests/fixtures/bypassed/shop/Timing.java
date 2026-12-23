package shop;

import java.time.Clock;
import java.util.Date;
import java.util.HashMap;
import java.util.Map;

public class Timing {
    private final Clock clock;
    private final Map<String, Long> started = new HashMap<>();

    public Timing(Clock clock) {
        this.clock = clock;
    }

    void begin(String id) {
        started.put(id, System.currentTimeMillis());
    }

    long end(String id) {
        return System.currentTimeMillis() - started.get(id);
    }

    long viaHelper(Runnable work) {
        long before = now();
        work.run();
        return now() - before;
    }

    private long now() {
        return System.currentTimeMillis();
    }

    long age(Date from) {
        return new Date().getTime() - from.getTime();
    }

    long remaining(long deadline) {
        return deadline - System.currentTimeMillis();
    }
}
