package org.springframework.web.reactive.function.client;

import java.util.concurrent.CompletableFuture;
import org.springframework.http.ResponseEntity;

public interface WebClient {
  ResponseSpec retrieve(String url);

  interface Builder {
    WebClient build();
  }

  interface ResponseSpec {
    <T> CompletableFuture<ResponseEntity<T>> toEntity(Class<T> type);
  }
}
