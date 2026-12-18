package p;

import java.util.concurrent.atomic.AtomicInteger;
import org.springframework.stereotype.Component;

@Component
class Limits {
    private volatile int max;
    private volatile int hits;
    private AtomicInteger calls = new AtomicInteger();
    private volatile int peak;
    private volatile int total;

    synchronized void override(int m) {
        max = m;
    }

    void hit() {
        hits++;
    }

    void call() {
        calls.incrementAndGet();
    }

    void record(int value) {
        if (value > peak) {
            peak = value;
        }
    }

    void add(int n) {
        total = total + n;
    }
}
