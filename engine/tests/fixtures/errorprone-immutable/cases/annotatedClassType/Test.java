import static java.lang.annotation.ElementType.TYPE_USE;

import java.lang.annotation.Target;

@Target(TYPE_USE)
@interface A {}

class Test {
  Object o = new @A Object();
}
