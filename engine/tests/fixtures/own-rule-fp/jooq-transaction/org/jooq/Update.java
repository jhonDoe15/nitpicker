package org.jooq;

public interface Update {
  Update set(Object field, Object value);
  int execute();
}
