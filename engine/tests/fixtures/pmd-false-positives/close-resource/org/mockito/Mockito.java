package org.mockito;

public class Mockito {
  public static <T> T mock(Class<T> type) { return null; }
  public static <T> T spy(T object) { return object; }
  public static <T> T spy(Class<T> type) { return null; }
}
