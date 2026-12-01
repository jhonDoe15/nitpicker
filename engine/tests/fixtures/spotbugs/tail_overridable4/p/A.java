package p;

public class A {
    private int size = compute();
    private int other;

    {
        other = compute();
        refresh();
    }

    public A() {
    }

    public A(int size) {
        this.size = size;
        sharedHelper();
    }

    public A(long size) {
        sharedHelper();
    }

    private void sharedHelper() {
        refresh();
    }

    public int compute() {
        return 1 + other;
    }

    public void refresh() {
        size++;
    }

    static class Inner {
        Inner() {
            ping();
        }

        void ping() {
        }
    }

    enum Mode {
        ON;

        Mode() {
            touch();
        }

        void touch() {
        }
    }
}
