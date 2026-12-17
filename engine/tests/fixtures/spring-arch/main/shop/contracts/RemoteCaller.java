package shop.contracts;

import org.springframework.http.HttpEntity;
import org.springframework.http.ResponseEntity;
import org.springframework.web.client.RestTemplate;

public class RemoteCaller {
  private RestTemplate client;

  public ResponseEntity<String> post(HttpEntity<String> body) {
    return null;
  }
}
