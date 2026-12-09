package av;

import com.google.auto.value.AutoValue;
import javax.annotation.Nullable;

@AutoValue
abstract class Factory {
  static Factory of(Integer count, @Nullable Long total, String name) {
    return new AutoValue_Factory(count, total, name);
  }

  abstract Integer count();

  abstract Long total();

  abstract String name();

  static Factory other(Integer count, Long total, String name) {
    return new AutoValue_Factory(count, total, name);
  }
}

@AutoValue
abstract class FactoryReordered {
  abstract Integer count();

  abstract Long total();

  static FactoryReordered of(Integer count, Long total) {
    return new AutoValue_FactoryReordered(total, count);
  }
}

@AutoValue
abstract class FactoryTwoStatements {
  abstract Integer count();

  static FactoryTwoStatements of(Integer count) {
    count++;
    return new AutoValue_FactoryTwoStatements(count);
  }
}

@AutoValue
abstract class FactoryMismatch {
  abstract Integer count();

  abstract String name();

  static FactoryMismatch of(String name, Integer count) {
    return new AutoValue_FactoryMismatch(name, count);
  }

  static FactoryMismatch later(Integer count, String name) {
    return new AutoValue_FactoryMismatch(count, name);
  }
}

@AutoValue
abstract class FactoryCast {
  abstract Integer count();

  static FactoryCast of(Integer count) {
    return new AutoValue_FactoryCast((Integer) count);
  }
}

@AutoValue
abstract class FactoryPrimitiveParameter {
  abstract Integer count();

  abstract Long total();

  static FactoryPrimitiveParameter of(int count, Long total) {
    return new AutoValue_FactoryPrimitiveParameter(count, total);
  }
}
