export class Batch {
  private items: Order[] = [];
  add(order: Order) { this.items = [...this.items, order]; }
}
