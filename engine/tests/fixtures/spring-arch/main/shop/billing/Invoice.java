package shop.billing;

import java.util.List;
import java.util.function.Supplier;
import shop.orders.Order;
import shop.orders.internal.*;

/** Reaches into `orders.internal`, which only `orders` may use, in every way a class file records. */
@Uses(ViaAnnotation.class)
public class Invoice {
  Order allowedTopPackage;
  ViaField field;
  List<ViaGeneric> generic;
  ViaArray[][] array;

  void param(ViaParam value) {}

  void creates() {
    Object made = new ViaNew();
  }

  void callsStatic() {
    ViaStatic.make();
  }

  Class<?> literal() {
    return ViaLiteral.class;
  }

  Object cast(Object value) {
    Object cast = (ViaCast) value;
    return cast;
  }

  boolean instanceCheck(Object value) {
    return value instanceof ViaInstanceof;
  }

  Supplier<Object> reference() {
    return ViaRef::make;
  }

  ViaReturn returns() {
    return null;
  }

  void throwing() throws ViaThrows {}

  @Marks(ViaEnumValue.ON)
  void marked() {}

  Object arrays() {
    Object[] created = new ViaArrayNew[1];
    Object[][] matrix = new ViaMulti[1][1];
    Class<?> literal = ViaArrayLit[].class;
    return new Object[] {created, matrix, literal};
  }

  void catching() {
    try {
      callsStatic();
    } catch (ViaCatchOnly ignored) {
      // the handler's catch type is the only mention of the class
    }
  }

  static class Nested {
    ViaNested held;
  }

  Runnable anonymous() {
    return new Runnable() {
      @Override
      public void run() {
        ViaAnonymous.class.getName();
      }
    };
  }
}
