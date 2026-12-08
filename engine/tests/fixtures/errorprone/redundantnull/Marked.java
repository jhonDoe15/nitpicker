package redundantnull;

import static java.util.Objects.requireNonNull;

import java.util.Objects;
import org.jspecify.annotations.Nullable;

public class Marked {
  String field = "";
  @Nullable String nullableField;

  String result() {
    return "";
  }

  @Nullable String nullableResult() {
    return null;
  }

  void compare(String parameter, @Nullable String nullableParameter) {
    String local = "x";
    if (field == null) {}
    if (parameter != null) {}
    if (local == null) {}
    if (result() != null) {}
    if (this == null) {}
    if (new Object() == null) {}
    if (null == parameter) {}
    if (nullableField == null) {}
    if (nullableParameter == null) {}
    if (nullableResult() == null) {}
    if (Objects.isNull(parameter)) {}
    requireNonNull(parameter);
  }
}
