package reactor.core.publisher;

import java.time.Duration;
import java.util.function.Function;

public abstract class Flux<T> {
  public static <T> Flux<T> just(T value) {
    return null;
  }

  public abstract Flux<T> timeout(Duration limit);

  public abstract <R> Flux<R> map(Function<T, R> change);

  public abstract <R> Flux<R> flatMap(Function<T, Mono<R>> next);

  public abstract Flux<T> onErrorReturn(T value);

  public abstract T blockLast();

  public abstract T blockLast(Duration limit);
}
