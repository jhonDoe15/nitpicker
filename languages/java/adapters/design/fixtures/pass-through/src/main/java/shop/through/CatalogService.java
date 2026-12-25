package shop.through;

class CatalogService {
  private final Catalog catalog;

  CatalogService(Catalog catalog) {
    this.catalog = catalog;
  }

  String find(String sku) {
    return catalog.find(sku);
  }

  void rename(String sku, String name) {
    catalog.rename(sku, name);
  }

  void remove(String sku) {
    if (sku.isBlank()) {
      return;
    }
    catalog.remove(sku);
  }
}
