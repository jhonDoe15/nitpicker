package org.springframework.transaction.support;

import java.util.function.Consumer;

public interface TransactionOperations {
    void executeWithoutResult(Consumer<Object> action);
}
