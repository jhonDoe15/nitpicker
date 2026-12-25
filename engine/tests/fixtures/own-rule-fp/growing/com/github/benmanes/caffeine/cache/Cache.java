package com.github.benmanes.caffeine.cache;

public interface Cache<K, V> {
  void put(K key, V value);

  V getIfPresent(K key);

  void invalidate(K key);
}
