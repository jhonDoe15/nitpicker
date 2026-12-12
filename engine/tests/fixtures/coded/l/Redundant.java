package l;

import java.io.IOException;
import java.util.function.Function;
import java.util.function.Supplier;

public final class Redundant {
    public interface Api {
        public static final int LIMIT = 1;

        public abstract void call();

        public static class Nested {
        }
    }

    final void method() {
    }

    void blocks(int a, int b) {
        if (a > b) {
        }
        for (int i = 0; i < a; i++) {
        }
        while (a < b) {
            a++;
        }
        {
        }
        try {
            a++;
        } finally {
        }
    }

    int parens(int a, int b) {
        int c = (a + b);
        int d = (a) * b;
        boolean e = (a > b) && (b > 0);
        return (c + d) + (e ? 1 : 0);
    }

    void catches() {
        try {
            throw new IOException("x");
        } catch (IOException e) {
            System.out.println(e.getMessage());
        } catch (IllegalStateException e) {
            System.out.println(e.getMessage());
        } catch (RuntimeException e) {
            throw e;
        }
    }

    void lambdas() {
        Function<String, Integer> length = s -> s.length();
        Function<String, Integer> parse = s -> Integer.parseInt(s);
        Supplier<Object> make = () -> new Object();
        Runnable print = () -> System.out.println();
        Function<String, String> keep = s -> s.trim().toUpperCase();
        System.out.println(length.apply("a") + parse.apply("1") + make.get().hashCode() + keep.apply(" b"));
        print.run();
    }
}
