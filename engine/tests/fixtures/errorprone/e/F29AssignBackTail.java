package e;

import com.google.errorprone.annotations.CheckReturnValue;
import java.util.List;
import java.util.function.Consumer;

@CheckReturnValue
class F29AssignBackTail {
    static class Chain<X> {
        Chain<X> chain() {
            return this;
        }

        Chain<?> any() {
            return this;
        }

        <T> T pick() {
            throw new UnsupportedOperationException();
        }

        X value() {
            throw new UnsupportedOperationException();
        }
    }

    static class Base {
        Base add(int value) {
            return this;
        }

        Base me() {
            return this;
        }
    }

    interface Source {
        default Source next() {
            return this;
        }
    }

    static class Impl implements Source {
        @Override
        public Source next() {
            Source.super.next();
            return this;
        }
    }

    static class Outer extends Base {
        int calls;

        class Inner {
            void run() {
                calls++;
                Outer.super.add(1);
                Outer.super.me();
            }
        }
    }

    interface Setter<V> {
        void set(V value);
    }

    void lambdas() {
        Consumer<Chain<String>> c = (var x) -> x.chain();
        Consumer<Chain<String>> d = (Chain<String> x) -> x.chain();
    }

    void anonymous() {
        var anon = new Chain<String>() { };
        anon.chain();
    }

    void results(Chain<String> text, Chain<?> any) {
        text.any();
        any.any();
        any.chain();
        text.pick();
        any.value();
    }

    <T extends Chain<T>> void own(Chain<T> chain, T each, Chain<? extends Chain<String>> up) {
        chain.pick();
        each.pick();
        chain.value();
        up.value();
    }

    static <T extends Base> void captured(Consumer<Setter<T>> declare, List<? extends Base> items) {
        declare.accept((var value) -> value.add(1));
        Consumer<T> each = (var value) -> value.add(2);
        items.forEach((var item) -> item.add(3));
    }
}
