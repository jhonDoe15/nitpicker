package av;

import com.google.auto.value.AutoValue;

interface HasCount {
  Integer count();
}

@AutoValue
abstract class Overrides implements HasCount {
  @Override
  public abstract Integer count();

  abstract Long total();

  @SuppressWarnings("AutoValueBoxedValues")
  abstract Double quiet();
}

@SuppressWarnings("AutoValueBoxedValues")
@AutoValue
abstract class AllQuiet {
  abstract Integer count();
}

abstract class NotAutoValue {
  abstract Integer count();
}

@AutoValue
interface AsInterface {
  Integer count();

  Long total();
}

class Outer {
  @AutoValue
  abstract static class Nested {
    abstract Integer count();
  }
}

@AutoValue
abstract class FactorySuppressed {
  abstract Integer count();

  @SuppressWarnings("AutoValueBoxedValues")
  static FactorySuppressed of(Integer count) {
    return new AutoValue_FactorySuppressed(count);
  }
}

@AutoValue
abstract class BuilderSuppressed {
  abstract Integer count();

  @AutoValue.Builder
  abstract static class Builder {
    @SuppressWarnings("AutoValueBoxedValues")
    abstract Builder count(Integer count);

    abstract BuilderSuppressed build();
  }
}
