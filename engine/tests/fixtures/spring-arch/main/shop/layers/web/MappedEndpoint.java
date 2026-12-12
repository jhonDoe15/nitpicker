package shop.layers.web;

import shop.layers.data.Endpoint;
import shop.layers.data.LayerService;
import shop.layers.data.StoreMarker;

/** A controller and a repository only through the project's role file. */
public class MappedEndpoint implements Endpoint {
  private final MarkedStore store = new MarkedStore();
  private final LayerService service = null;

  @StoreMarker
  public static class MarkedStore {
    LayerService service;
  }
}
