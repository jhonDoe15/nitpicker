package shop.ddd;

import java.util.Map;
import org.jmolecules.ddd.types.AggregateRoot;
import org.jmolecules.ddd.types.Entity;
import org.jmolecules.ddd.types.Identifier;
import org.jmolecules.ddd.types.ValueObject;

class Customer implements AggregateRoot<Customer, Customer.Id> {
  static final class Id implements Identifier {}
}

class Product implements AggregateRoot<Product, Customer.Id> {}

class Basket implements AggregateRoot<Basket, Customer.Id> {
  private Note note;
  private Part[] parts;

  static class Part implements Entity<Basket, String> {}
}

class Holder<T> {
  private T value;
  private Map<String, ? extends T> more;
}

class Middle<U extends Product> extends Holder<U> {}

class Shipment extends Middle<Product> implements AggregateRoot<Shipment, Customer.Id> {}

class Generic<E extends Customer> implements AggregateRoot<Generic<E>, Customer.Id> {
  private E item;
}

record Money(Customer owner, long cents) implements ValueObject {}

class Listed<V extends Customer> extends Holder<java.util.List<V>> implements AggregateRoot<Listed<V>, Customer.Id> {}
