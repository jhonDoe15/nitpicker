package shop.billing;

import shop.orders.internal.ViaCatch;
import shop.orders.internal.ViaInterface;
import shop.orders.internal.ViaSuper;

public class Receipt extends ViaSuper implements ViaInterface {
  void catching() {
    try {
      throw new ViaCatch();
    } catch (ViaCatch caught) {
      // the handler's catch type
    }
  }
}
