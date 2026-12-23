package org.jooq;

public interface Insert {
  Insert set(Object field, Object value);
  Insert select(Object query);
  int execute();
}
