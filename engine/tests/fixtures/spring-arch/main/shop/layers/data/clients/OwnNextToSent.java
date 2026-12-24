package shop.layers.data.clients;

import org.springframework.http.ResponseEntity;
import org.springframework.stereotype.Service;
import org.springframework.web.client.RestTemplate;

@Service
public class OwnNextToSent {
  private RestTemplate rest;

  private String load() {
    return rest.getForEntity("/price", String.class).toString();
  }

  public ResponseEntity<String> create() {
    load();
    return new ResponseEntity<>();
  }
}
