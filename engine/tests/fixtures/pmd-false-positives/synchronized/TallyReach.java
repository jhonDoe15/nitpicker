public class TallyReach {
    private static int total;
    private int count;

    synchronized void inc() { // R
        count++;
    }

    synchronized void moveCountTo(TallyReach target) { // R
        target.count += count;
        count = 0;
    }

    void steal(TallyReach other) {
        other.count = 0;
    }

    synchronized void add() { // R
        TallyReach.total++;
    }

    void addUnderLock() {
        synchronized (this) { // R
            total++;
        }
    }
}
