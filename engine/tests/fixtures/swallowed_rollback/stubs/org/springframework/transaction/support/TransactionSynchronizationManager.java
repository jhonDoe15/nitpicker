package org.springframework.transaction.support;

public abstract class TransactionSynchronizationManager {
    public static void registerSynchronization(TransactionSynchronization synchronization) {}

    public static boolean isSynchronizationActive() {
        return false;
    }
}
