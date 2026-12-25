package org.springframework.transaction.interceptor;

import org.springframework.transaction.TransactionStatus;

public abstract class TransactionAspectSupport {
    public static TransactionStatus currentTransactionStatus() {
        return null;
    }
}
