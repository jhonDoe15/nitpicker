package av;

import com.google.auto.value.AutoValue;
import javax.annotation.Nullable;

@AutoValue
abstract class Built {
  abstract Integer count();

  abstract Long total();

  abstract String name();

  abstract Builder toBuilder();

  @AutoValue.Builder
  abstract static class Builder {
    abstract Builder count(Integer count);

    abstract Builder setTotal(Long total);

    abstract Builder name(String name);

    abstract Integer count();

    abstract Long total();

    abstract Built build();
  }
}

@AutoValue
abstract class Prefixed {
  abstract Integer getCount();

  abstract Boolean isOn();

  abstract Builder toBuilder();

  @AutoValue.Builder
  interface Builder {
    Builder setCount(Integer count);

    Builder count(Integer count);

    Builder setOn(Boolean on);

    Builder on(Boolean on);

    Integer getCount();

    Prefixed build();
  }
}

@AutoValue
abstract class AllPrefixed {
  abstract Integer getCount();

  abstract boolean isOn();

  @AutoValue.Builder
  abstract static class Builder {
    abstract Builder count(@Nullable Integer count);

    abstract Builder setCount(Integer count);

    abstract Builder setOn(boolean on);

    abstract AllPrefixed build();
  }
}

@AutoValue
abstract class NoneFixed {
  abstract int count();

  @AutoValue.Builder
  abstract static class Builder {
    abstract Builder count(Integer count);

    abstract NoneFixed build();
  }
}

@AutoValue
abstract class Generic<T> {
  abstract Integer count();

  abstract T value();

  @AutoValue.Builder
  abstract static class Builder<T> {
    abstract Builder<T> count(Integer count);

    abstract Builder<T> value(T value);

    abstract Generic<T> build();
  }
}
