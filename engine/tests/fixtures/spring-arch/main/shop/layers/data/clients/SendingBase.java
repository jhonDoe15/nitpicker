package shop.layers.data.clients;

import org.springframework.http.ResponseEntity;
import org.springframework.web.client.RestTemplate;

public abstract class SendingBase {
  private RestTemplate rest;

  protected ResponseEntity<String> send(String url) {
    return rest.getForEntity(url, String.class);
  }

  protected ResponseEntity<String> made() {
    return new ResponseEntity<>();
  }
}
