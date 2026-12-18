package shop.http;

import jakarta.annotation.PostConstruct;
import java.util.Optional;
import java.util.function.Supplier;
import org.springframework.web.client.RestTemplate;

class StartupClients {
  private RestTemplate client;
  private Supplier<RestTemplate> deferred;

  @PostConstruct
  void prepare() {
    client = Optional.ofNullable(buildClient()).orElseGet(() -> new RestTemplate());
    sharedFactory();
    deferred = () -> new RestTemplate(); // violation: SpringHttpClientPerCall
  }

  private RestTemplate buildClient() {
    return new RestTemplate();
  }

  private RestTemplate sharedFactory() {
    return new RestTemplate(); // violation: SpringHttpClientPerCall
  }

  RestTemplate perRequest(StartupClients other) {
    return other.sharedFactory();
  }
}
