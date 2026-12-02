package p;

public class A {
    private int size;

    public A() {
        refresh();
    }

    public A(int size) {
        this.size = size;
        this.refresh();
    }

    public A(A other) {
        other.refresh();
    }

    public A(String s) {
        hidden();
        pinned();
        fixed();
        reset();
        Helper.run();
    }

    public void refresh() {
        size++;
    }

    private void hidden() {
        size--;
    }

    public final void pinned() {
        size = 0;
    }

    public static void reset() {
    }

    protected void fixed() {
    }

    static class Helper {
        static void run() {
        }
    }
}

final class Sealed {
    Sealed() {
        update();
    }

    void update() {
    }
}
