package p;

public class A {
    static class Box {
        int x;
        void init() {
            x = 1;
        }
        int get() {
            return x;
        }
    }

    private volatile Box box;
    private volatile Box other;
    private volatile Box reader;
    private volatile Box local;
    private final Object lock = new Object();

    Box initAfter() {
        if (box == null) {
            synchronized (lock) {
                if (box == null) {
                    box = new Box();
                    box.init();
                }
            }
        }
        return box;
    }

    Box fieldAfter() {
        if (other == null) {
            synchronized (lock) {
                if (other == null) {
                    other = new Box();
                    other.x = 1;
                }
            }
        }
        return other;
    }

    Box getterAfter() {
        if (reader == null) {
            synchronized (lock) {
                if (reader == null) {
                    reader = new Box();
                    reader.get();
                }
            }
        }
        return reader;
    }

    Box localFirst() {
        if (local == null) {
            synchronized (lock) {
                if (local == null) {
                    Box made = new Box();
                    made.init();
                    local = made;
                }
            }
        }
        return local;
    }
}
