package shop.layers.data.clients;

import java.util.List;
import org.springframework.http.ResponseEntity;
import org.springframework.stereotype.Service;
import org.springframework.web.client.RestTemplate;

@Service
public class OwnResponse {
  private RestTemplate rest;
  private List<RestTemplate> spares;

  public String price() {
    return rest.getForObject("/price", String.class);
  }

  public ResponseEntity<String> create() {
    price();
    return new ResponseEntity<>();
  }
}
