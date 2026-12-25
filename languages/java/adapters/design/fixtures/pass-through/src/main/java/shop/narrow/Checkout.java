package shop.narrow;

public class Checkout {
  private final CatalogService service;
  private final Catalog catalog;

  public Checkout(CatalogService service, Catalog catalog) {
    this.service = service;
    this.catalog = catalog;
  }

  public String buy(String sku) {
    return service.find(sku) + catalog;
  }
}
