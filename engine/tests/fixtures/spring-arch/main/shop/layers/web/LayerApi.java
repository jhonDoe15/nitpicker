package shop.layers.web;

import org.springframework.web.bind.annotation.GetMapping;
import shop.layers.data.LayerItem;

public interface LayerApi {
  @GetMapping
  LayerItem show(String id);

  default LayerItem unmapped() {
    return null;
  }
}
