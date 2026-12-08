package com.google.common.nullargstub;

import javax.annotation.CheckForNull;
import org.jspecify.annotations.NullUnmarked;
import org.jspecify.annotations.Nullable;

/** What a Guava class in a null-marked package looks like to NullArgumentForNonNullParameter. */
public final class Guava {
  private Guava() {}

  public static void take(String value) {}

  public static void takeObject(Object value) {}

  public static void takeNullable(@Nullable String value) {}

  public static void takeJavaxNullable(@javax.annotation.Nullable String value) {}

  public static void takeCheckForNull(@CheckForNull String value) {}

  public static void takeVarargs(String... values) {}

  public static <T> void takeGeneric(T value) {}

  public static <T> void takeGenericNullable(@Nullable T value) {}

  public static void takePrimitive(int value) {}

  public static void takeTwo(String first, @Nullable String second) {}

  public static void takeArray(String[] values) {}

  public static void takeNullableArray(@Nullable String[] values) {}

  @NullUnmarked
  public static void takeUnmarked(String value) {}

  public static void takeMany(String first, String second, String third) {}

  public static class Nested {
    public Nested(String value) {}
  }

  public class Inner {
    public Inner(String value) {}
  }

  public enum Kind {
    ONE(null),
    TWO("two");

    Kind(String value) {}
  }

  public record Pair(String left, @Nullable String right) {}

  public interface Callback {
    void call(String value);
  }
}
