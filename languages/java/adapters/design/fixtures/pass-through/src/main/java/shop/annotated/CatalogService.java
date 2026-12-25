package shop.annotated;

@Named
class CatalogService {
  private final Catalog catalog;

  CatalogService(Catalog catalog) {
    this.catalog = catalog;
  }

  String find(String sku) {
    return catalog.find(sku);
  }

  @Deprecated
  void rename(String sku, String name) {
    catalog.rename(sku, name);
  }

  void remove(String sku) {
    catalog.remove(sku);
  }
}
