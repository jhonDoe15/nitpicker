export class PriceList {
  private products: Product[] = [];
  load(products: Product[]): void {
    this.products = products;
  }
  total(orders: Order[]): number {
    let total = 0;
    for (const order of orders) {
      total += this.products.find((product) => product.id === order.productId)?.price ?? 0;
    }
    return total;
  }
}