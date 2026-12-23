package org.jooq;

public interface TransactionalCallable<T> {
  T run(Configuration configuration) throws Throwable;
}
