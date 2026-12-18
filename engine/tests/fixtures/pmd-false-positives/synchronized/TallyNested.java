import java.io.File;

public class TallyNested {
    private int hits;
    private int other;

    void resetHits() {
        hits = 0;
    }

    void setOther() {
        synchronized (this) { // R
            other = 1;
        }
    }

    void write() {
        new File("scratch.txt").delete();
    }

    class Inner {
        synchronized void hit() { // R
            hits++;
        }

        void touch() {
            synchronized (this) { // R
                other = 5;
            }
        }

        void viaOuterThis() {
            synchronized (this) { // R
                TallyNested.this.write();
            }
        }

        private void write() {
        }
    }

    enum Dial {
        INSTANCE;

        private int level;

        synchronized void raise() { // R
            level++;
        }

        void drop() {
            level = 0;
        }
    }
}
