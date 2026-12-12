package av;

import com.google.auto.value.AutoValue;

@AutoValue
abstract class Constant {
  static final String QUIET = "AutoValueBoxedValues";

  abstract Integer count();

  @SuppressWarnings(QUIET)
  abstract Long total();
}
