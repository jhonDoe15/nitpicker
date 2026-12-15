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

    private void zeroCount() {
        count = 0;
    }

    synchronized void wipeMine() { // R
        zeroCount();
    }

    void wipeOther(TallyReach other) {
        other.zeroCount();
    }
}
