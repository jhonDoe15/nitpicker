package p;

public class A {
    boolean ready;
    void s() {
        label: { System.out.println(); if (ready) break label; }
    }

    void multiline() {
        label: {
            System.out.println();
            if (ready) break label;
        }
    }

    void followed() {
        label: { if (ready) break label; System.out.println(); }
    }

    void otherTarget() {
        outer: {
            inner: { if (ready) break outer; }
            System.out.println();
        }
    }
}
