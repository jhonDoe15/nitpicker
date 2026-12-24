package org.springframework.retry;

public interface RetryOperations {
    <T> T execute(RetryCallback<T> callback);
}
