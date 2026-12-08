package shop.layers.data;

import jakarta.servlet.http.HttpServletRequest;
import java.util.function.Supplier;
import org.springframework.http.ResponseEntity;
import org.springframework.stereotype.Service;
import shop.layers.web.LayerController;

@Service
public class LayerService {
  private Supplier<ResponseEntity<String>> later;

  String read(HttpServletRequest request) {
    return null;
  }

  Class<LayerController> controller() {
    return LayerController.class;
  }
}
