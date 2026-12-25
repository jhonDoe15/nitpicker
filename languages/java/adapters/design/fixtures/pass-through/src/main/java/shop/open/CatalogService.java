package shop.open;

public class CatalogService {
  private final Catalog catalog;

  public CatalogService(Catalog catalog) {
    this.catalog = catalog;
  }

  public String find(String sku) {
    return catalog.find(sku);
  }

  public void rename(String sku, String name) {
    catalog.rename(sku, name);
  }

  public void remove(String sku) {
    catalog.remove(sku);
  }
}
