package p;

import java.time.Duration;
import reactor.core.publisher.Flux;
import reactor.core.publisher.Mono;

abstract class Prices {
  private static final Duration LIMIT = Duration.ofSeconds(5);

  abstract Mono<String> remote(String sku);

  abstract Flux<String> all();

  String limitRightBeforeTheWait(String sku) {
    return remote(sku).timeout(LIMIT).block();
  }

  String limitThenLocalSteps(String sku) {
    return remote(sku).timeout(LIMIT).map(String::trim).onErrorReturn("none").block();
  }

  String limitInAVariable(String sku) {
    Mono<String> limited = remote(sku).timeout(LIMIT);
    return limited.block();
  }

  String limitOnEachItem() {
    return all().timeout(LIMIT).blockLast();
  }

  String limitInTheWait(String sku) {
    return remote(sku).block(LIMIT);
  }

  String noLimit(String sku) {
    return remote(sku).map(String::trim).block();
  }

  String secondCallAfterTheLimit(String sku) {
    return remote(sku).timeout(LIMIT).flatMap(this::remote).block();
  }

  String limitOnlyInsideAStep(String sku) {
    return remote(sku).flatMap(other -> remote(other).timeout(LIMIT)).block();
  }

  String limitOnAnotherVariable(String sku) {
    Mono<String> limited = remote(sku).timeout(LIMIT);
    Mono<String> open = remote(sku);
    String first = limited.block();
    return first + open.block();
  }

  String noLimitOnEachItem() {
    return all().blockLast();
  }
}
