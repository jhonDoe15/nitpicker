import com.google.errorprone.annotations.Immutable;
import com.google.errorprone.annotations.ImmutableTypeParameter;
import java.util.ArrayList;
import java.util.List;
import java.util.function.Supplier;

class Undecided {
    @Immutable
    static class Box<@ImmutableTypeParameter T> {
        Box() {}

        Box(T t) {}
    }

    static <X> void gen(Box<X> b) {}

    static void many(Box<List<String>>... b) {}

    static class Holder<E> {
        void put(Box<E> b) {}
    }

    Box<List<String>> field;

    void a(boolean flag) {
        gen(new Box<>(new ArrayList<String>()));
        Box<List<String>> c = flag ? new Box<>() : null;
        java.util.function.Supplier<Box<List<String>>> s = () -> new Box<>();
        many(new Box<>());
        many(new Box<>(), new Box<>());
        this.field = new Box<>();
    }

    <T> void b(Holder<T> h) {
        h.put(new Box<>());
    }
}
