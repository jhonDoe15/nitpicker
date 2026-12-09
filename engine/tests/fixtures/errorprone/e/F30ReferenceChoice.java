package e;

import com.google.errorprone.annotations.CanIgnoreReturnValue;
import com.google.errorprone.annotations.CheckReturnValue;
import java.util.List;
import java.util.function.BiConsumer;
import java.util.function.Consumer;
import java.util.function.Function;
import java.util.function.Supplier;

@CheckReturnValue
class F30ReferenceChoice {
    interface IntSink {
        void take(int value);
    }

    interface StringsSink {
        void take(String[] values);
    }

    interface Runner {
        void run();
    }

    interface TwoInts {
        void take(int a, int b);
    }

    interface ListSink<T> {
        void take(List<T> values);
    }

    static class V {
        static int f(int... xs) {
            return 0;
        }

        static int f(int a, int... xs) {
            return 0;
        }

        static int g(Object... xs) {
            return 0;
        }

        @CanIgnoreReturnValue
        static int g(String a) {
            return 0;
        }

        static int h(String... xs) {
            return 0;
        }

        @CanIgnoreReturnValue
        static int h(Object a) {
            return 0;
        }

        static <T> T pick(T... xs) {
            return null;
        }

        static <T> int count(List<T> xs) {
            return 0;
        }

        @CanIgnoreReturnValue
        static int count(Object xs) {
            return 0;
        }

        int m(String s) {
            return 0;
        }

        @CanIgnoreReturnValue
        int m(Object o) {
            return 0;
        }

        @CanIgnoreReturnValue
        int n(Integer s) {
            return 0;
        }

        int n(long o) {
            return 0;
        }

        int k(int... values) {
            return 0;
        }

        @CanIgnoreReturnValue
        int k(Integer one) {
            return 0;
        }

        static int z(String... xs) {
            return 0;
        }

        static int z(String a, String... xs) {
            return 0;
        }
    }

    void refs(V v) {
        Runner c = V::f;
        Consumer<String> d = V::g;
        Consumer<Integer> e = V::g;
        Consumer<String> f = V::h;
        Consumer<Integer> g = V::h;
        StringsSink h = V::h;
        Consumer<String> i = V::pick;
        Runner j = V::pick;
        ListSink<String> k = V::count;
        Consumer<String> l = V::count;
        Consumer<String> m = v::m;
        Consumer<Integer> n = v::m;
        BiConsumer<V, String> o = V::m;
        BiConsumer<V, Integer> p = V::m;
        IntSink q = v::n;
        Consumer<Integer> r = v::n;
        IntSink s = v::k;
        Consumer<Integer> t = v::k;
        Runner u = v::k;
        TwoInts w = v::k;
        Runner z = V::z;
        StringsSink zz = V::z;
    }
}
