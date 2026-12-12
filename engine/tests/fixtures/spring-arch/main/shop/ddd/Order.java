package shop.ddd;

import java.util.List;
import java.util.function.Supplier;
import org.jmolecules.ddd.types.AggregateRoot;
import org.jmolecules.ddd.types.Association;
import org.jmolecules.ddd.types.Identifier;

public class Order implements AggregateRoot<Order, Order.Id> {
  private List<LineItem> lines;
  private Customer customer;
  private Association<Customer, Customer.Id> byId;
  @org.jmolecules.ddd.annotation.Association private Customer marked;
  private Supplier<Product> lazy;
  private Note note;
  private Money total;
  private static Product cached;

  public static final class Id implements Identifier {}
}
