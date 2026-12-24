package org.springframework.retry;

public interface RetryCallback<T> {
    T doWithRetry(Object context);
}
