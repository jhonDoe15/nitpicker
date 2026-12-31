package org.jboss.seam.log;
public interface Log {
  void info(Object a, Object... b);
  void error(Object a, Throwable b, Object... c);
}
