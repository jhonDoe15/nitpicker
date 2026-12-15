public class TallyClock {
    private static int total;

    static synchronized void inc() { // R
        total++;
    }

    static void reset() {
        synchronized (other.TallyClock.class) { // R
            total = 0;
        }
    }

    synchronized void globalHit() { // R
        TallyGlobal.hits++;
    }

    void globalBlockHit() {
        synchronized (this) { // R
            TallyGlobal.hits++;
        }
    }
}
