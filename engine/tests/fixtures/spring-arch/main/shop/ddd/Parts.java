package shop.ddd;

import org.jmolecules.ddd.types.AggregateRoot;
import org.jmolecules.ddd.types.Entity;

class LineItem implements Entity<Order, String> {
  private Product product;
  private Tag tag;
}

abstract class BaseEntity<A extends AggregateRoot<A, ?>> implements Entity<A, String> {}

class Tag extends BaseEntity<Order> {
  private Customer owner;
  private Basket.Part part;
}

@org.jmolecules.ddd.annotation.Entity
class Note {
  private Product product;
}
