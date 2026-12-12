package e;

import com.google.errorprone.annotations.DoNotCall;
import java.util.function.BiConsumer;
import java.util.function.Consumer;
import java.util.function.Function;
import java.util.function.Supplier;

class F30DoNotCallReferences {
    interface IntSink {
        void take(int value);
    }

    static class D {
        @DoNotCall
        static void f(String s) {
        }

        static void f(Integer i) {
        }

        @DoNotCall
        final void g(String s) {
        }

        final void g(Object o) {
        }

        @DoNotCall
        static void h(int... xs) {
        }

        static void h(long x) {
        }

        @DoNotCall
        final void k() {
        }

        static void k(D d, int x) {
        }

        D() {
        }

        D(int x) {
        }

        @DoNotCall
        final int size() {
            return 0;
        }
    }

    static class E extends D {
    }

    <T extends D> void generic(T t, Consumer<T> sink) {
        Consumer<T> a = D::k;
        Consumer<T> b = T::k;
        Function<T, Integer> c = T::size;
        Runnable r = t::k;
    }

    <T extends String> void bound(D d) {
        Consumer<T> a = D::f;
        Consumer<T> b = d::g;
    }

    void refs(D d) {
        Consumer<String> a = D::f;
        Consumer<Integer> b = D::f;
        Consumer<String> c = d::g;
        Consumer<Object> e = d::g;
        IntSink f = D::h;
        Runnable g = D::h;
        Consumer<D> h = D::k;
        BiConsumer<D, Integer> i = D::k;
        Supplier<D> j = D::new;
        Function<Integer, D> k = D::new;
        Function<E, Integer> l = E::size;
        Runnable m = d::k;
    }
}
