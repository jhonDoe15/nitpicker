package app;

import java.util.List;

public class Orders {
    public static int counter = 0;
    public static final int LIMIT = 10;

    void empty() {}

    void print(List<String> names, String name) {
        System.out.println("names: " + names);
        System.out.println();
        if (name == name) {
            return;
        }
        if (name.equals("admin")) {
            System.err.println(name);
        }
        if ("admin".equals(name)) {
            counter++;
        }
    }

    void poll() throws InterruptedException {
        for (int i = 0; i < 3; i++) {
            Thread.sleep(100);
        }
        Thread.sleep(5);
    }

    int load() {
        try {
            return counter;
        } catch (RuntimeException e) {
        } finally {
            if (counter > LIMIT) {
                throw new IllegalStateException("too many");
            }
        }
        return 0;
    }

    int done() {
        return 1;
    }

    ClassLoader loader() {
        return getClass().getClassLoader();
    }

    synchronized void locked() {
        synchronized (this) {
            counter--;
        }
    }

    private int size;

    Orders(int size) {
        this.size = size;
    }

    void finish() {
        log(1);
        finish();
        log(
            size
        );
    }

    void log(int value) {}
}
