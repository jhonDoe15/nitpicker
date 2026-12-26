package org.springframework.transaction.support;

import java.util.function.Consumer;
import org.springframework.transaction.PlatformTransactionManager;
import org.springframework.transaction.TransactionDefinition;
import org.springframework.transaction.TransactionStatus;

public class TransactionTemplate extends DefaultTransactionDefinition {
    public TransactionTemplate(PlatformTransactionManager transactions) {}

    public TransactionTemplate(PlatformTransactionManager transactions, TransactionDefinition definition) {}

    public void executeWithoutResult(Consumer<TransactionStatus> action) {
        action.accept(null);
    }
}
