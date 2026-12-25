package org.springframework.transaction;

public interface SavepointManager {
    Object createSavepoint();

    void rollbackToSavepoint(Object savepoint);
}
