package org.springframework.util;

public abstract class ReflectionUtils {
    public static void rethrowRuntimeException(Throwable failure) {}

    public static void handleReflectionException(Exception ex) {
        throw new IllegalStateException(ex);
    }
}
