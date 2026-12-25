package org.springframework.transaction.support;

import java.util.function.Consumer;
import org.springframework.transaction.PlatformTransactionManager;
import org.springframework.transaction.TransactionStatus;

public class TransactionTemplate {
    public TransactionTemplate(PlatformTransactionManager transactions) {}

    public final void setIsolationLevel(int level) {}

    public void executeWithoutResult(Consumer<TransactionStatus> action) {
        action.accept(null);
    }
}
