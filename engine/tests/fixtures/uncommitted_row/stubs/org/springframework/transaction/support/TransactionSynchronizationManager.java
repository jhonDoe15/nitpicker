package org.springframework.transaction.support;

public final class TransactionSynchronizationManager {
    public static native boolean isSynchronizationActive();

    public static native void registerSynchronization(TransactionSynchronization synchronization);
}
