package av;

final class AutoValue_Factory extends Factory {
  AutoValue_Factory(Integer p0, Long p1, String p2) {}

  @Override
  Integer count() {
    return null;
  }

  @Override
  Long total() {
    return null;
  }

  @Override
  String name() {
    return null;
  }
}

final class AutoValue_FactoryReordered extends FactoryReordered {
  AutoValue_FactoryReordered(Long p0, Integer p1) {}

  @Override
  Integer count() {
    return null;
  }

  @Override
  Long total() {
    return null;
  }
}

final class AutoValue_FactoryTwoStatements extends FactoryTwoStatements {
  AutoValue_FactoryTwoStatements(Integer p0) {}

  @Override
  Integer count() {
    return null;
  }
}

final class AutoValue_FactoryMismatch extends FactoryMismatch {
  AutoValue_FactoryMismatch(String p0, Integer p1) {}

  AutoValue_FactoryMismatch(Integer p0, String p1) {}

  @Override
  Integer count() {
    return null;
  }

  @Override
  String name() {
    return null;
  }
}

final class AutoValue_FactoryCast extends FactoryCast {
  AutoValue_FactoryCast(Integer p0) {}

  @Override
  Integer count() {
    return null;
  }
}

final class AutoValue_FactoryPrimitiveParameter extends FactoryPrimitiveParameter {
  AutoValue_FactoryPrimitiveParameter(Integer p0, Long p1) {}

  @Override
  Integer count() {
    return null;
  }

  @Override
  Long total() {
    return null;
  }
}

final class AutoValue_FactorySuppressed extends FactorySuppressed {
  AutoValue_FactorySuppressed(Integer p0) {}

  @Override
  Integer count() {
    return null;
  }
}

final class AutoValue_FactoryFirst extends FactoryFirst {
  AutoValue_FactoryFirst(Integer p0, Long p1, Double p2) {}

  @Override
  Integer count() {
    return null;
  }

  @Override
  Long total() {
    return null;
  }

  @Override
  Double ratio() {
    return null;
  }
}

final class AutoValue_GenericFactory<T> extends GenericFactory<T> {
  AutoValue_GenericFactory(Integer p0, T p1) {}

  @Override
  Integer count() {
    return null;
  }

  @Override
  T value() {
    return null;
  }
}

final class AutoValue_Varargs extends Varargs {
  AutoValue_Varargs(Integer p0, Integer p1) {}

  @Override
  Integer count() {
    return null;
  }

  @Override
  Integer total() {
    return null;
  }
}
