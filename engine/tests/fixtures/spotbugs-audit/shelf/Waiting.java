package shelf;

import java.util.function.BiFunction;
import java.util.function.Function;
import java.util.function.Predicate;

class Waiting {
    static class Box<T> {
        Box(T held) {
        }

        Box<T> with(Object more) {
            return this;
        }

        static <A> A of(A held, Object more) {
            return held;
        }
    }

    static class Pair {
        Pair(Box<String> box, Object more) {
        }
    }

    static class Typed<T> {
        Typed(Box<T> box, Object more) {
        }
    }

    static class Outer {
        class Inner {
            Inner(Object more) {
            }
        }

        static Outer of(Outer outer) {
            return outer;
        }
    }

    static class QualifiedWithArgument extends Outer.Inner {
        QualifiedWithArgument() {
            Outer.of(new Outer() { int second; }).super(new Object() { int first; });
        }
    }

    static void plain(Box<String> box, Object more) {
    }

    static <T> void typed(Box<T> box, Object more) {
    }

    static <T> void applied(Function<T, Object> step, T more) {
    }

    static <T> void appliedToBox(Function<T, Object> step, Box<T> box) {
    }

    static <T, U> void appliedBesideBox(Box<U> box, Function<T, Object> step, T more) {
    }

    static <R> void result(Function<String, R> step, Object more) {
    }

    static <T, U> void both(Function<T, Object> one, Function<U, Object> two, T first, U second) {
    }

    static <T> void tested(Predicate<T> test, T more) {
    }

    static <T> void combined(BiFunction<? super T, String, Object> step, T more, Object last) {
    }

    static void untyped(Function<String, Object> step, Object more) {
    }

    static void any(Object... all) {
    }

    static class Calls {
        static void plainMethod() {
            plain(new Box<>(null) { int first; }, Box.of(new Object() { int second; }, null));
        }

        static void typedMethod() {
            typed(new Box<>(null) { int second; }, Box.of(new Object() { int first; }, null));
        }

        static void typedMethodInParentheses() {
            typed((new Box<>(null) { int second; }), Box.of(new Object() { int first; }, null));
        }

        static void typeArgumentsWritten() {
            Waiting.<String>typed(new Box<>(null) { int first; }, Box.of(new Object() { int second; }, null));
            Waiting.<String>appliedToBox(text -> new Object() { int third; }, new Box<>("") { int fourth; });
        }

        static void constructors() {
            new Pair(new Box<>(null) { int first; }, Box.of(new Object() { int second; }, null));
            new Typed<>(new Box<>(null) { int fourth; }, Box.of(new Object() { int third; }, null));
            new Pair(new Box<>(null) { int sixth; }, Box.of(new Object() { int seventh; }, null)) { int fifth; };
        }

        static void variableArguments() {
            any(new Box<>(null) { int first; }, Box.of(new Object() { int second; }, null));
        }
    }

    static class Lambdas {
        static void waits() {
            applied(text -> new Object() { int second; }, Box.of(new Object() { int first; }, null));
            applied((text -> new Object() { int fourth; }), Box.of(new Object() { int third; }, null));
            applied(true ? text -> new Object() { int sixth; } : null, Box.of(new Object() { int fifth; }, null));
            applied(text -> new Object() { int eighth; }, new Object() { int seventh; });
        }

        static void waitsForTheBox() {
            appliedToBox(text -> new Object() { int second; }, new Box<>("") { int first; });
        }

        static void doesNotWaitForTheBox() {
            appliedBesideBox(new Box<>("") { int second; }, text -> new Object() { int first; }, "");
        }

        static void onlyTheResultIsTyped() {
            result(text -> new Object() { int first; }, Box.of(new Object() { int second; }, null));
        }

        static void twoOfThem() {
            both(one -> new Object() { int second; }, two -> new Object() { int third; }, "", Box.of(new Object() { int first; }, null));
        }

        static void otherInterfaces() {
            tested(text -> new Object() { int second; } == null, Box.of(new Object() { int first; }, null));
            combined((one, two) -> new Object() { int fourth; }, "", Box.of(new Object() { int third; }, null));
        }

        static void typedParameter() {
            applied((String text) -> new Object() { int first; }, Box.of("", new Object() { int second; }));
        }

        static void untypedMethod() {
            untyped(text -> new Object() { int first; }, Box.of(new Object() { int second; }, null));
        }
    }

    interface RowConsumer<R> {
        R read(String text);
    }

    static <R> R rows(RowConsumer<R> reader, Object more) {
        return null;
    }

    static <T> void testedTwice(Predicate<T> one, Predicate<T> other, T more) {
    }

    static class GenericConstructor {
        <T> GenericConstructor(Box<T> box, Object more) {
        }

        GenericConstructor() {
            this(new Box<>(null) { int second; }, Box.of(new Object() { int first; }, null));
        }

        static void create() {
            new GenericConstructor(new Box<>(null) { int second; }, Box.of(new Object() { int first; }, null));
        }
    }

    static class InheritsOverload extends Base {
        void overloaded(String text, Object more) {
        }

        void call() {
            overloaded(new Box<>(null) { int second; }, Box.of(new Object() { int first; }, null));
        }
    }

    static class Base {
        <T> void overloaded(Box<T> box, Object more) {
        }
    }

    static class InDoubt {
        static void ownInterface() {
            rows(text -> new Object() { int first; }, Box.of(new Object() { int second; }, null));
        }

        static void lambdaInsideACall() {
            testedTwice(one -> new Object() { int first; } == null, Predicate.not(two -> new Object() { int second; } == null), "");
        }
    }
}
