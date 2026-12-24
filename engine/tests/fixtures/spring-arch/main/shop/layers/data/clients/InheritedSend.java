package shop.layers.data.clients;

import org.springframework.http.ResponseEntity;
import org.springframework.stereotype.Service;

@Service
public class InheritedSend extends SendingBase {
  public ResponseEntity<String> status(String id) {
    return send("/status/" + id);
  }
}
