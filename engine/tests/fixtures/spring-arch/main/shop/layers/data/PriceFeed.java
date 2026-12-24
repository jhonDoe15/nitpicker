package shop.layers.data;

import jakarta.servlet.http.HttpServletRequest;
import org.springframework.http.ResponseEntity;
import org.springframework.stereotype.Service;
import org.springframework.web.reactive.function.client.WebClient;

@Service
public class PriceFeed {
  private final WebClient client;

  public PriceFeed(WebClient.Builder builder) {
    client = builder.build();
  }

  public ResponseEntity<String> fetch(HttpServletRequest request) {
    return client.retrieve("/prices").toEntity(String.class).join();
  }
}
