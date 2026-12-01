package shop.shared;

import shop.orders.Order;

/** `shared` must not know a feature, not even its top package. */
public class Leaky {
  Order order;
}
