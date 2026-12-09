package reactor.core.publisher;

import java.util.List;
import java.util.function.Function;

public abstract class Flux<T> {
    public static <T> Flux<T> fromIterable(Iterable<? extends T> items) {
        return null;
    }

    public final <R> Flux<R> map(Function<? super T, ? extends R> mapper) {
        return null;
    }

    public final <R> Flux<R> flatMap(Function<? super T, ? extends Mono<? extends R>> mapper) {
        return null;
    }

    public final Flux<List<T>> buffer(int size) {
        return null;
    }
}
