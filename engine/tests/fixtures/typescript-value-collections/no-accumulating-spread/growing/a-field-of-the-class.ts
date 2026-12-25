export class Batch {
  private items: Order[] = [];
  addAll(orders: Order[]) {
    for (const order of orders) this.items = [...this.items, order];
  }
}
