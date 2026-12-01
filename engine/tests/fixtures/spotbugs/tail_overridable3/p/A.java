package p;

import java.util.function.Supplier;

public abstract class A {
    private int size;
    private Supplier<Integer> supplier;

    protected A() {
        supplier = this::count;
        Runnable r = () -> refresh();
        r.run();
        Runnable q = new Runnable() {
            public void run() {
                refresh();
            }
        };
        q.run();
    }

    protected A(int size) {
        guarded();
        packaged();
        generate();
        this.size = size;
    }

    public int count() {
        return size + (supplier == null ? 0 : 1);
    }

    public void refresh() {
        size++;
    }

    protected void guarded() {
    }

    void packaged() {
    }

    protected abstract void generate();
}
