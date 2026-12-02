package p;

public class W {
    volatile int[] both = new int[1];
    volatile int[] method;
    volatile int[] block;
    static volatile int[] staticBlock;
    static volatile int[] staticMethod;
    volatile int[] outside = new int[1];
    volatile int[] viaLambda;
    volatile int[] viaThis;
    volatile int[] viaCtorOnly;
    volatile int[] nulled = null;
    volatile int[] inCtorAndLambda;

    {
        block = new int[1];
    }

    static {
        staticBlock = new int[1];
    }

    W() {
        viaThis = new int[2];
        this.viaCtorOnly = new int[2];
        inCtorAndLambda = new int[1];
    }

    void reset() {
        both = new int[2];
        method = new int[2];
        staticMethod = new int[2];
    }

    Runnable lambda() {
        return () -> {
            viaLambda = new int[2];
            inCtorAndLambda = new int[2];
        };
    }
}

class Writer {
    void write(W w) {
        w.outside = new int[3];
    }
}
