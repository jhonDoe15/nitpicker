package p;

import java.time.Duration;
import reactor.core.publisher.Mono;

abstract class Stock {
  private static final Duration LIMIT = Duration.ofSeconds(5);

  abstract Mono<String> remote(String sku);

  private Mono<String> limited(String sku) {
    return remote(sku).map(String::trim).timeout(LIMIT);
  }

  private Mono<String> sometimesLimited(String sku) {
    if (sku.isEmpty()) {
      return remote("none");
    }
    return remote(sku).timeout(LIMIT);
  }

  String helperWithALimit(String sku) {
    return limited(sku).block();
  }

  String localStepsAfterTheHelper(String sku) {
    return this.limited(sku).map(String::trim).block();
  }

  String moreWorkAfterTheHelper(String sku) {
    return limited(sku).flatMap(this::remote).block();
  }

  String helperWithOneOpenReturn(String sku) {
    return sometimesLimited(sku).block();
  }

  String variableReplacedLater(String sku) {
    Mono<String> answer = remote(sku).timeout(LIMIT);
    answer = remote("other");
    return answer.block();
  }
}
