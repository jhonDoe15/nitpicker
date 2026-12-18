package shop.http;

import jakarta.annotation.PostConstruct;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.util.Optional;
import java.util.function.Supplier;
import org.springframework.web.client.RestClient;
import org.springframework.web.client.RestTemplate;
import org.springframework.web.reactive.function.client.WebClient;

class StartupClients {
  private RestTemplate client;
  private WebClient web;
  private HttpClient jdk;
  private Supplier<RestTemplate> deferred;

  @PostConstruct
  void prepare() {
    client = Optional.ofNullable(buildClient()).orElseGet(() -> new RestTemplate());
    client.setErrorHandler(client.getErrorHandler());
    client.getForObject("https://shop.example.com", String.class); // violation: SpringNoPostConstructIo
    web = WebClient.builder().baseUrl("https://shop.example.com").build();
    jdk = HttpClient.newBuilder().build();
    web.get().uri("/later").retrieve().bodyToMono(String.class);
    RestClient.create().get().uri("/later");
    RestClient.create().get().uri("/warm").retrieve().toBodilessEntity(); // violation: SpringNoPostConstructIo
    web.get().uri("/warm").retrieve().bodyToMono(String.class).block(); // violation: SpringNoPostConstructIo
    jdk.sendAsync(request(), HttpResponse.BodyHandlers.discarding()); // violation: SpringNoPostConstructIo
    sharedFactory();
    deferred = () -> new RestTemplate(); // violation: SpringHttpClientPerCall
  }

  private HttpRequest request() {
    return HttpRequest.newBuilder(java.net.URI.create("https://shop.example.com")).build();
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
