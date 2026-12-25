package reactor.core.publisher;

import java.time.Duration;
import java.util.function.Function;

public abstract class Mono<T> {
  public static <T> Mono<T> just(T value) {
    return null;
  }

  public abstract Mono<T> timeout(Duration limit);

  public abstract <R> Mono<R> map(Function<T, R> change);

  public abstract <R> Mono<R> flatMap(Function<T, Mono<R>> next);

  public abstract Mono<T> onErrorReturn(T value);

  public abstract T block();

  public abstract T block(Duration limit);
}
