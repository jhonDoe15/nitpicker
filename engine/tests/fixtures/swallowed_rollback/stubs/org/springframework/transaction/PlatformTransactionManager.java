package org.springframework.transaction;

public interface PlatformTransactionManager {
    default TransactionStatus getTransaction(TransactionDefinition definition) {
        return null;
    }

    default void commit(TransactionStatus status) {}

    default void rollback(TransactionStatus status) {}
}
