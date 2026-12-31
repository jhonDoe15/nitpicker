package v;

import java.util.List;
import java.util.function.BiConsumer;
import java.util.function.Consumer;
import java.util.function.Function;

class Refs {
    static void eat(Item item) {}

    static String name(Item item) {
        return "";
    }

    static <T> List<T> consumed(Consumer<T> consumer) {
        return null;
    }

    static <T, R> List<T> mapped(Function<T, R> function) {
        return null;
    }

    static <T, U> List<U> paired(BiConsumer<T, U> consumer) {
        return null;
    }

    static <T> List<T> listed(Runnable runnable) {
        return null;
    }

    static void take(Item item, Object other) {}

    void casts() {
        Item one = (Item) consumed(Refs::eat).get(0);
        Object two = (Object) consumed(Refs::eat).get(0);
        Item three = (Item) mapped(Refs::name).get(0);
        Item four = (Item) paired(Refs::take).get(0);
        Object five = (Object) paired(Refs::take).get(0);
        Object six = (Object) listed(() -> {}).get(0);
    }
}
