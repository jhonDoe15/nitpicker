package org.springframework.transaction.support;

import java.util.function.Consumer;
import org.springframework.transaction.TransactionStatus;

public interface TransactionOperations {
    <T> T execute(TransactionCallback<T> action);

    static TransactionOperations withoutTransaction() {
        return null;
    }

    default void executeWithoutResult(Consumer<TransactionStatus> action) {}
}
