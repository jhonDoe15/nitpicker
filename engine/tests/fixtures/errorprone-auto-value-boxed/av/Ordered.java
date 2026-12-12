package av;

import com.google.auto.value.AutoValue;
import org.jspecify.annotations.Nullable;

@AutoValue
abstract class BuilderFirst {
  @AutoValue.Builder
  abstract static class Builder {
    abstract Builder setCount(Integer count);

    abstract Builder total(@Nullable Long total);

    abstract Builder setFlag(Boolean flag);

    abstract Integer count();

    abstract Builder name(String name);

    abstract BuilderFirst build();
  }

  abstract Integer count();

  abstract Long total();

  abstract Boolean flag();

  abstract String name();
}

@AutoValue
abstract class FactoryFirst {
  static FactoryFirst create(Integer count, @Nullable Long total, Double ratio) {
    return new AutoValue_FactoryFirst(count, total, ratio);
  }

  abstract Integer count();

  abstract Long total();

  abstract @Nullable Double ratio();
}

@AutoValue
abstract class Bounded<T extends Integer> {
  abstract T value();

  abstract Integer count();

  abstract Builder<T> toBuilder();

  @AutoValue.Builder
  abstract static class Builder<T extends Integer> {
    abstract Builder<T> value(T value);

    abstract Builder<T> count(Integer count);

    abstract Builder count(Long count);

    abstract T value();

    abstract Bounded<T> build();
  }
}

@AutoValue
abstract class GenericFactory<T> {
  abstract Integer count();

  abstract T value();

  static <T> GenericFactory<T> of(Integer count, T value) {
    return new AutoValue_GenericFactory<>(count, value);
  }
}

@AutoValue
abstract class QuietBuilder {
  abstract Integer count();

  abstract Builder toBuilder();

  @SuppressWarnings("AutoValueBoxedValues")
  @AutoValue.Builder
  abstract static class Builder {
    abstract Builder count(Integer count);

    @SuppressWarnings("all")
    abstract Builder setCount(Integer count);

    abstract QuietBuilder build();
  }
}

@AutoValue
abstract class Prefixes {
  abstract Integer getURL();

  abstract Integer getX();

  abstract boolean isOk();

  @AutoValue.Builder
  abstract static class Builder {
    abstract Builder setURL(Integer url);

    abstract Builder uRL(Integer url);

    abstract Builder x(Integer x);

    abstract Builder setX(Integer x);

    abstract Prefixes build();
  }
}

@AutoValue
abstract class Varargs {
  abstract Integer count();

  abstract Integer total();

  static Varargs of(Integer count, Integer... total) {
    return new AutoValue_Varargs(count, total[0]);
  }

  static Varargs of2(Integer count, Integer total) {
    // a comment
    return new AutoValue_Varargs(count, total);
  }
}

@AutoValue
abstract class Quiet {
  @SuppressWarnings("all")
  abstract Integer count();

  @SuppressWarnings({"unchecked", "AutoValueBoxedValues"})
  abstract Long total();

  abstract Byte other();
}
