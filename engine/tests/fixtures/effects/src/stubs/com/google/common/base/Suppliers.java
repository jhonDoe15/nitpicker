package com.google.common.base;

import java.util.concurrent.TimeUnit;

public final class Suppliers {
    public static <T> Supplier<T> memoize(Supplier<T> delegate) {
        return delegate;
    }

    public static <T> Supplier<T> memoizeWithExpiration(Supplier<T> delegate, long duration, TimeUnit unit) {
        return delegate;
    }
}
