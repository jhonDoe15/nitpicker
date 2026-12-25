export class PriceList {
  private products: Product[] = [];
  fill(products: Product[]): void {
    this.products = products;
  }
  async total(orders: Order[]): Promise<void> {
    for (const order of orders) {
      await save(this.products.find((product) => product.id === order.productId));
    }
  }
}