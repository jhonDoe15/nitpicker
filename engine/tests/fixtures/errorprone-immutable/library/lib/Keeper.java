package lib;

import com.google.errorprone.annotations.ImmutableTypeParameter;

public final class Keeper {
  private Keeper() {}

  public static <@ImmutableTypeParameter T> T keep(T value) {
    return value;
  }

  public static Object pass(Object value) {
    return value;
  }
}
