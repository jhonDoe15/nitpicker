package p;

import org.junit.jupiter.api.Test;

class Restores {
    static final String KEY = "c";

    @Test
    void clearsByConstant() {
        String old = System.getProperty(KEY);
        System.setProperty(KEY, "v"); // reported
        if (old == null) {
            System.clearProperty(KEY);
        } else {
            System.setProperty(KEY, old);
        }
    }

    void run() {}

    @Test
    void clearsOrSets() {
        String old = System.getProperty("k");
        System.setProperty("k", "v"); // reported
        run();
        if (old == null) {
            System.clearProperty("k");
        } else {
            System.setProperty("k", old);
        }
    }

    @Test
    void clearsInTheElseBranch() {
        String saved = System.getProperty("e");
        System.setProperty("e", "v"); // reported
        if (saved != null) {
            System.setProperty("e", saved);
        } else {
            System.clearProperty("e");
        }
    }

    @Test
    void clearsWhenThereWasAValue() {
        String old = System.getProperty("w");
        System.setProperty("w", "v"); // reported
        if (old != null) {
            System.clearProperty("w"); // reported
        }
    }

    @Test
    void clearsAnotherKey() {
        String old = System.getProperty("a");
        System.setProperty("a", "v"); // reported
        if (old == null) {
            System.clearProperty("b"); // reported
        }
    }

    @Test
    void clearsWithoutASavedValue(String given) {
        System.setProperty("n", "v"); // reported
        if (given == null) {
            System.clearProperty("n"); // reported
        }
    }
}
