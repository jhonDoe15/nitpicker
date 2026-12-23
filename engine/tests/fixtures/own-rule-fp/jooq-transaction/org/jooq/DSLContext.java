package org.jooq;

public interface DSLContext {
  Insert insertInto(Object table);
  Update update(Object table);
  Select selectFrom(Object table);
  int fetchCount(Object table);
  void transaction(TransactionalRunnable work);
  <T> T transactionResult(TransactionalCallable<T> work);
}
