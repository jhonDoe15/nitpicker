package shop.billing;

import java.lang.annotation.*;
import shop.orders.internal.ViaEnumValue;

/** Its own member type reaches into `orders.internal`; the use with an enum value below does too. */
@Retention(RetentionPolicy.RUNTIME)
@Target(ElementType.METHOD)
public @interface Marks {
  ViaEnumValue value();
}
