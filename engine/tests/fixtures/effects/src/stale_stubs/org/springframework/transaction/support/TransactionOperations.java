package org.springframework.transaction.support;

import java.util.function.Function;

public interface TransactionOperations {
    <T> T execute(Function<Object, T> action);
}
