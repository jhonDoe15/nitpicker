package org.apache.commons.lang3.builder;

import java.util.Collection;

public class EqualsBuilder {
  public static boolean reflectionEquals(Object a, Object b, Collection<String> c) { return true; }
  public static boolean other(Object a, Object b, Collection<String> c) { return true; }
  public static EqualsBuilder of() { return null; }
  public static int two(Object o) { return 1; }
  public boolean isEquals() { return true; }
  public EqualsBuilder append(Object a, Object b) { return this; }
}
