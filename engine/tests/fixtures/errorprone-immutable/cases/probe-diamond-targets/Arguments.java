import com.google.errorprone.annotations.Immutable;
import com.google.errorprone.annotations.ImmutableTypeParameter;
import java.util.ArrayList;
import java.util.List;

class Arguments {
    @Immutable
    static class Box<@ImmutableTypeParameter T> {
        Box() {}
    }

    @Immutable
    static class Num<@ImmutableTypeParameter T extends Number> {
        Num() {}
    }

    @Immutable
    static class Pair<@ImmutableTypeParameter A, @ImmutableTypeParameter B> {
        Pair() {}
    }

    static class Holder<E> {
        void put(Box<E> b) {}

        void wild(Box<? super E> b) {}
    }

    static void sup(Box<? super ArrayList<String>> b) {}

    static void ext(Box<? extends List<String>> b) {}

    static void any(Box<?> b) {}

    static void num(Num<?> n) {}

    static void pair(Pair<String, List<String>> p) {}

    static void many(Box<List<String>>... b) {}

    static void over(Box<List<String>> b) {}

    static void over(String s) {}

    static void nested(Box<Box<List<String>>> b) {}

    Box<List<String>> field;

    void a(Holder<List<String>> h, Holder<String> hs, Holder<?> hw) {
        sup(new Box<>());
        ext(new Box<>());
        any(new Box<>());
        num(new Num<>());
        pair(new Pair<>());
        over(new Box<>());
        nested(new Box<>());
        h.put(new Box<>());
        hs.put(new Box<>());
        h.wild(new Box<>());
        Box<List<String>> local; local = new Box<>();
        Box<?> w; w = new Box<>();
        Num<?> n; n = new Num<>();
        field = (new Box<>());
    }

}
