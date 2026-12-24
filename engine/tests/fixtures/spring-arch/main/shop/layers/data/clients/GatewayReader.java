package shop.layers.data.clients;

import java.util.Optional;
import org.springframework.stereotype.Service;

@Service
public class GatewayReader {
  String read(SendingBase gateway) {
    return Optional.of(gateway.made()).map(response -> response.toString()).orElse("");
  }
}
