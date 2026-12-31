package a;

public strictfp class Modifiers {
    interface Inner {
        public static final int ONE = 1;

        public abstract void method(final int a);

        public static class Nested {}
    }

    static enum Kind {
        A;

        private Kind() {}
    }

    @interface Mark {
        public abstract int value();
    }

    static final record Pair(int a) {}

    private final void hidden() throws Exception {
        try (final java.io.Closeable a = null) {
            final Runnable b = () -> {};
        } catch (final RuntimeException _) {
        }
        java.util.function.IntUnaryOperator c = (final int _) -> 1;
        for (final int _ : new int[0]) {}
    }

    private static class Hidden {
        public Hidden() {}
    }
}
