package com.google.common.cache;

public interface LoadingCache<K, V> extends Cache<K, V> {
    V get(K key) throws Exception;

    V getUnchecked(K key);
}
