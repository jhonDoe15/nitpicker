package org.springframework.transaction.support;

import org.springframework.transaction.TransactionDefinition;

public class DefaultTransactionDefinition implements TransactionDefinition {
    public final void setIsolationLevel(int level) {}
}
