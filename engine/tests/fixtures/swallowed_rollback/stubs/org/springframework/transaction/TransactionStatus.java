package org.springframework.transaction;

public interface TransactionStatus extends SavepointManager {
    void setRollbackOnly();

    boolean isRollbackOnly();
}
