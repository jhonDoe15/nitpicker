package av;

import com.google.auto.value.AutoValue;
import javax.annotation.Nullable;

@AutoValue
abstract class Plain {
  abstract Integer count();

  abstract java.lang.Long total();

  abstract Boolean isOn();

  abstract int raw();

  abstract @Nullable Double maybe();

  @Nullable
  abstract Short declared();

  abstract String name();

  abstract Integer[] many();

  abstract Character letter();

  abstract Byte little();

  abstract Float ratio();

  Integer computed() {
    return 1;
  }

  abstract Integer withArgument(int value);

  static Plain create() {
    return null;
  }
}
