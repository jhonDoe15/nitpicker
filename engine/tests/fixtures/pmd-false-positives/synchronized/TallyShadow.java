public class TallyShadow {

    private final Object lock = new Object();
    private int count;

    void add() {
        synchronized (lock) { // R
            count++;
        }
    }

    void sneaky(Object lock) {
        synchronized (lock) { // R
            count = 0;
        }
    }

    void addViaThis() {
        synchronized (this.lock) { // R
            count++;
        }
    }
}
