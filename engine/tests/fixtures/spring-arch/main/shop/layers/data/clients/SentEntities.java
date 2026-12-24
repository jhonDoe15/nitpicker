package shop.layers.data.clients;

import java.util.concurrent.Callable;
import java.util.concurrent.CompletableFuture;
import java.util.function.Function;
import org.springframework.http.ResponseEntity;
import org.springframework.retry.annotation.Recover;
import org.springframework.stereotype.Service;
import org.springframework.web.client.RestTemplate;

@Service
public class SentEntities {
  @interface Guarded {
    String fallbackMethod();
  }

  private RestTemplate rest;
  private ResponseEntity<String> last;

  public ResponseEntity<String> direct() {
    return rest.getForEntity("/a", String.class);
  }

  @Guarded(fallbackMethod = "standIn")
  public ResponseEntity<String> throughHelper() {
    return check(direct());
  }

  private ResponseEntity<String> check(ResponseEntity<String> response) {
    return response;
  }

  private ResponseEntity<String> standIn() {
    return null;
  }

  @Recover
  public ResponseEntity<String> recover(IllegalStateException failure) {
    return null;
  }

  public CompletableFuture<ResponseEntity<String>> later() {
    return CompletableFuture.supplyAsync(() -> rest.getForEntity("/b", String.class));
  }

  public CompletableFuture<ResponseEntity<String>> reference() {
    return CompletableFuture.supplyAsync(this::direct);
  }

  public Function<Class<String>, ResponseEntity<String>> bound(String url) {
    return type -> rest.getForEntity(url, type);
  }

  public Callable<ResponseEntity<String>> callback() {
    return new Callable<>() {
      @Override
      public ResponseEntity<String> call() {
        return rest.getForEntity("/c", String.class);
      }
    };
  }
}
