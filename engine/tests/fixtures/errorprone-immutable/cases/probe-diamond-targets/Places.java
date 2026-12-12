import com.google.errorprone.annotations.Immutable;
import com.google.errorprone.annotations.ImmutableTypeParameter;
import java.util.ArrayList;
import java.util.List;

class Places {
    @Immutable
    static class Box<@ImmutableTypeParameter T> {
        Box() {}

        Box(T t) {}
    }

    static void take(Box<String> b) {}

    static void takeList(Box<List<String>> b) {}

    static <X> void gen(Box<X> b) {}

    void over(Box<List<String>> b) {}

    Box<List<String>> field;

    Box<List<String>> made() {
        return null;
    }

    void a(boolean flag) {
        take(new Box<>());
        takeList(new Box<>());
        field = new Box<>();
        Object o = new Box<>(new ArrayList<String>());
        over(new Box<>());
        this.over(new Box<>());
        Box<?> w = new Box<>();
        Box<? extends List<String>> x = new Box<>();
    }
}
