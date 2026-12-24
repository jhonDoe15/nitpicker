package p;

import org.springframework.scheduling.annotation.Async;

class Overloads {
    void text(Object value) {}

    @Async
    void text(String... values) {}

    @Async
    void number(long value) {}

    void number(Object value) {}

    void small(int value) {}

    @Async
    void small(long value) {}

    @Async
    void wide(long value) {}

    void wide(double value) {}

    @Async
    void reference(CharSequence value) {}

    void reference(Object value) {}

    @Async
    void any(Object value) {}

    void any(CharSequence value) {}

    void comparable(Object value) {}

    @Async
    void comparable(Comparable<?> value) {}

    void call(Integer boxed, short tiny, char letter, int count, String name) {
        text("a");
        number(boxed);
        small(tiny);
        small(letter);
        wide(count); // reported
        reference(name); // reported
        number(count); // reported
        any(name);
        comparable(name); // reported
        comparable(boxed); // reported
    }
}
