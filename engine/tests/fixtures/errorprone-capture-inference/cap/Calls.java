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
class Calls {
    static class Base {
        Base add(int value) {
            return this;
        }
    }

    static class Box<E> {
        static <Q extends Base> void sta(Box<Q> b, Consumer<Q> c) {}
        static <Q> void any(Box<? extends Q> b, Consumer<Q> c) {}
    }

    void a(Stream<? extends Base> stream, Stream<Base> plain) {
        stream.collect(Collectors.toList()).forEach(i -> i.add(1));
        Stream.concat(stream, stream).forEach(i -> i.add(2));
        plain.collect(Collectors.toList()).forEach(i -> i.add(3));
        Stream.concat(stream, plain).forEach(i -> i.add(4));
    }

    void b(List<? extends Base> p, List<Base> exact, boolean flag) {
        p.stream().map(i -> i).forEach(i -> i.add(5));
        Stream.of(p).forEach(l -> l.forEach(i -> i.add(6)));
        Stream.of(p).flatMap(Collection::stream).forEach(i -> i.add(7));
        (flag ? p : exact).forEach(i -> i.add(8));
        (flag ? exact : exact).forEach(i -> i.add(9));
        exact.stream().map(i -> i).forEach(i -> i.add(10));
        p.stream().map(i -> i.add(0)).forEach(i -> i.add(11));
    }

    void c(Box<? extends Base> any, Box<Base> mine) {
        Box.sta(any, i -> i.add(12));
        Box.sta(mine, i -> i.add(13));
        Box.any(any, i -> i.add(14));
        Box.any(mine, i -> i.add(15));
    }

    void d(CompletableFuture<Base> cb, CompletableFuture<? extends Base> cf) {
        cb.thenCombine(cf, (a, b) -> b.add(16));
        cb.thenCombine(cf, (a, b) -> a.add(17));
        cb.thenAccept(a -> a.add(18));
        cf.thenAccept(a -> a.add(19));
    }
}
