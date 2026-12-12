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
class Inferred {
    static class Base {
        Base add(int value) {
            return this;
        }

        Base self() {
            return this;
        }
    }

    static class Sub extends Base {}

    static <T> List<T> copy(Collection<? extends T> from) {
        return new ArrayList<>(from);
    }

    static <T> void each(List<T> one, List<T> two, Consumer<? super T> use) {}

    static <T> void both(Collection<? extends T> one, Collection<? extends T> two, Consumer<T> use) {}

    static <T> T first(List<? extends T> list) {
        return list.get(0);
    }

    static <T, R> R apply(T value, Function<? super T, ? extends R> f) {
        return f.apply(value);
    }

    static <K, V> void entries(Map<K, ? extends V> map, BiConsumer<K, V> use) {}

    static <T> void sup(List<? super T> sink, Consumer<T> use) {}

    void a(List<? extends Base> p, List<Base> exact, List<Sub> subs, List<? extends Sub> wsubs, Map<String, ? extends Base> m) {
        Collections.unmodifiableList(p).forEach(i -> i.add(1));
        copy(p).forEach(i -> i.add(2));
        copy(exact).forEach(i -> i.add(3));
        both(p, exact, i -> i.add(4));
        both(p, p, i -> i.add(5));
        both(p, subs, i -> i.add(6));
        both(subs, wsubs, i -> i.add(7));
        both(wsubs, wsubs, i -> i.add(8));
        first(p).add(9);
        apply(first(p), x -> x).add(10);
        apply(p, x -> x.get(0)).add(11);
        entries(m, (k, v) -> v.add(12));
        p.stream().map(Base::self).forEach(i -> i.add(13));
        p.stream().map(Function.identity()).forEach(i -> i.add(14));
        Optional.of(p).map(l -> l.get(0)).ifPresent(i -> i.add(15));
        p.stream().findFirst().ifPresent(i -> i.add(16));
        p.stream().sorted(Comparator.comparing(Object::toString)).forEach(i -> i.add(17));
        p.stream().filter(i -> i != null).collect(Collectors.toList()).forEach(i -> i.add(18));
        Stream.of(p, exact).forEach(l -> l.forEach(i -> i.add(20)));
        Stream.<List<? extends Base>>of(p).forEach(l -> l.forEach(i -> i.add(21)));
        p.stream().reduce((x, y) -> x).ifPresent(i -> i.add(22));
        CompletableFuture.completedFuture(first(p)).thenAccept(i -> i.add(23));
        p.stream().map(i -> { return i; }).forEach(i -> i.add(24));
        p.stream().map(i -> (Base) i).forEach(i -> i.add(25));
        p.stream().<Base>map(i -> i).forEach(i -> i.add(26));
        Optional.ofNullable(first(p)).orElse(null).add(27);
        Optional.ofNullable(first(p)).ifPresent(i -> i.add(28));
        Stream.concat(p.stream(), subs.stream()).forEach(i -> i.add(29));
        Stream.concat(wsubs.stream(), subs.stream()).forEach(i -> i.add(30));
        p.stream().flatMap(i -> Stream.of(i, i)).forEach(i -> i.add(31));
        p.stream().map(i -> i.self()).forEach(i -> i.add(32));
        Collections.singletonList(first(p)).forEach(i -> i.add(33));
        Collections.singletonList(exact.get(0)).forEach(i -> i.add(34));
        sup(exact, i -> i.add(36));
        p.stream().peek(i -> i.add(37)).count();
    }

    void b(CompletableFuture<Base> cb, CompletableFuture<? extends Base> cf, Supplier<? extends Base> s) {
        cb.thenAcceptBoth(cf, (a, b) -> b.add(40));
        cb.thenAcceptBoth(cf, (a, b) -> a.add(41));
        cf.thenApply(a -> a).thenAccept(a -> a.add(42));
        cf.thenApply(a -> a.add(0)).thenAccept(a -> a.add(43));
        cf.thenCompose(a -> CompletableFuture.completedFuture(a)).thenAccept(a -> a.add(44));
        CompletableFuture.supplyAsync(s).thenAccept(a -> a.add(45));
        Optional.of(s.get()).ifPresent(a -> a.add(46));
        cf.exceptionally(t -> null).thenAccept(a -> a.add(47));
        cb.applyToEither(cf, a -> a).thenAccept(a -> a.add(48));
    }
}
