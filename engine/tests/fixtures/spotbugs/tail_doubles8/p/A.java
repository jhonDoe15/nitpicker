package p;

import java.util.ArrayList;
import java.util.List;

public class A {
    static class Box {
        int x;
    }

    private Box box;
    private int[] values;
    private String text;
    private volatile int[] flags;
    private volatile List<String> names;
    private volatile Box plain;
    private final Object lock = new Object();

    Box viaLocal() {
        if (box == null) {
            synchronized (lock) {
                if (box == null) {
                    Box made = new Box();
                    made.x = 1;
                    box = made;
                }
            }
        }
        return box;
    }

    int[] array() {
        if (values == null) {
            synchronized (lock) {
                if (values == null) {
                    values = new int[4];
                    values[0] = 1;
                }
            }
        }
        return values;
    }

    String string() {
        if (text == null) {
            synchronized (lock) {
                if (text == null) {
                    text = String.valueOf(1);
                }
            }
        }
        return text;
    }

    int[] volatileArray() {
        if (flags == null) {
            synchronized (lock) {
                if (flags == null) {
                    flags = new int[4];
                    flags[0] = 1;
                }
            }
        }
        return flags;
    }

    List<String> volatileList() {
        if (names == null) {
            synchronized (lock) {
                if (names == null) {
                    names = new ArrayList<>();
                    names.add("a");
                }
            }
        }
        return names;
    }

    Box volatilePlain() {
        if (plain == null) {
            synchronized (lock) {
                if (plain == null) {
                    plain = new Box();
                }
            }
        }
        return plain;
    }
}
