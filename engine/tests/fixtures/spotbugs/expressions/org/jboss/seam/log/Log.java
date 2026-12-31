package org.jboss.seam.log;
public interface Log {
  void info(Object a, Object... b);
  void warn(Object a, Throwable b, Object... c);
  void error(Object a, Throwable b, Object... c);
}
