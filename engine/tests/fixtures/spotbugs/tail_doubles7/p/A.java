package p;

import java.util.function.Supplier;

public class A {
    private Object inst;
    private final Object lock = new Object();

    Supplier<Object> lazy() {
        return () -> {
            if (inst == null) {
                synchronized (lock) {
                    if (inst == null) {
                        inst = new Object();
                    }
                }
            }
            return inst;
        };
    }

    Runnable anon() {
        return new Runnable() {
            private Object mine;

            @Override
            public void run() {
                if (mine == null) {
                    synchronized (this) {
                        if (mine == null) {
                            mine = new Object();
                        }
                    }
                }
            }
        };
    }
}
