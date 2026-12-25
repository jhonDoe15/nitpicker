package reactor.core.publisher;

import java.time.Duration;
import java.util.concurrent.CompletionStage;
import java.util.function.Function;

public abstract class Mono<T> {
  public static <T> Mono<T> fromFuture(CompletionStage<T> answer) {
    return null;
  }

  public abstract Mono<T> timeout(Duration limit);

  public abstract <R> Mono<R> map(Function<T, R> change);

  public abstract T block();
}
