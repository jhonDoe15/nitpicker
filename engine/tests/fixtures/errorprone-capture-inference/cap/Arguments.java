package cap;

import com.google.errorprone.annotations.CheckReturnValue;
import java.util.ArrayList;
import java.util.Collection;
import java.util.Collections;
import java.util.Comparator;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.concurrent.CompletableFuture;
import java.util.function.BiConsumer;
import java.util.function.Consumer;
import java.util.function.Function;
import java.util.function.Supplier;
import java.util.stream.Collectors;
import java.util.stream.Stream;

@CheckReturnValue
class Arguments {
    static class Base {
        Base add(int value) {
            return this;
        }
    }

    static <T> T id(T value) {
        return value;
    }

    static <T> void two(T value, Consumer<T> use) {}

    static <T extends Base> void bounded(T value, Consumer<T> use) {}

    static <T> void box(List<T> value, Consumer<T> use) {}

    static <T> Optional<T> opt(List<? extends T> value) {
        return null;
    }

    void a(List<? extends Base> p, Supplier<? extends Base> s, Optional<? extends Base> o) {
        two(p.get(0), i -> i.add(1));
        two(s.get(), i -> i.add(2));
        bounded(p.get(0), i -> i.add(3));
        p.forEach(i -> two(i, j -> j.add(4)));
        p.forEach(i -> Optional.of(i).ifPresent(j -> j.add(5)));
        Optional.of(p.get(0)).ifPresent(j -> j.add(6));
        Stream.of(p.get(0)).forEach(j -> j.add(7));
        id(p.get(0)).add(8);
        Optional.of(id(p.get(0))).ifPresent(j -> j.add(9));
        opt(p).ifPresent(j -> j.add(10));
        Optional.of(opt(p).get()).ifPresent(j -> j.add(11));
        p.stream().map(i -> Optional.of(i)).forEach(x -> x.get().add(12));
        p.stream().map(i -> id(i)).forEach(x -> x.add(13));
        o.map(i -> i).ifPresent(x -> x.add(14));
        o.map(i -> id(i)).ifPresent(x -> x.add(15));
        two(o.get(), i -> i.add(16));
        two(o.orElse(null), i -> i.add(17));
        box(p, i -> i.add(18));
        two(p.stream().findFirst().get(), i -> i.add(19));
        p.stream().map(i -> new Base()).forEach(x -> x.add(20));
        Stream.of(s).map(Supplier::get).forEach(x -> x.add(21));
        Stream.of(s.get()).forEach(x -> x.add(22));
    }
}
