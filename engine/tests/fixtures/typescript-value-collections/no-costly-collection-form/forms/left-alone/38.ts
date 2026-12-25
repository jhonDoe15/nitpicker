export class PriceList {
  private products: Product[] = [];
  private refill(): void {
    this.products = read();
  }
  total(orders: Order[]): void {
    for (const order of orders) {
      this.refill();
      use(this.products.find((product) => product.id === order.productId));
    }
  }
}