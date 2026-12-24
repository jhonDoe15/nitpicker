package shop.layers.data.clients;

import org.springframework.stereotype.Service;

@Service
public class LookupService {
  public String name() {
    return "lookup";
  }

  static String constant() {
    return "constant";
  }
}
