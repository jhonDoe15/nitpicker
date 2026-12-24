package shop.layers.data.clients;

import org.springframework.http.ResponseEntity;
import org.springframework.stereotype.Service;

@Service
public class InheritedMade extends SendingBase {
  public ResponseEntity<String> accepted() {
    return made();
  }
}
