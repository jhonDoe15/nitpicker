package p;

import lombok.AccessLevel;
import lombok.Getter;

public class Counter {
    @Getter
    private int count;

    @Getter(AccessLevel.PRIVATE)
    private int hidden;

    @Getter
    private static int total;

    @Getter
    private boolean ready;

    public synchronized void setCount(int count) {
        this.count = count;
    }

    public synchronized void setHidden(int hidden) {
        this.hidden = hidden;
    }

    public static synchronized void setTotal(int value) {
        total = value;
    }

    public synchronized void setReady(boolean ready) {
        this.ready = ready;
    }
}
