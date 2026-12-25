package org.springframework.transaction.support;

import org.springframework.transaction.PlatformTransactionManager;

public class TransactionTemplate implements TransactionOperations {
    public TransactionTemplate(PlatformTransactionManager transactions) {}

    public final void setPropagationBehavior(int behavior) {}

    @Override
    public <T> T execute(TransactionCallback<T> action) {
        return action.doInTransaction(null);
    }
}
