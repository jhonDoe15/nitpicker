package com.github.benmanes.caffeine.cache;

import java.time.Duration;

public class Caffeine {
  public static Caffeine newBuilder() {
    return new Caffeine();
  }

  public Caffeine maximumSize(long size) {
    return this;
  }

  public Caffeine expireAfterWrite(Duration age) {
    return this;
  }

  public Caffeine recordStats() {
    return this;
  }

  public <K, V> Cache<K, V> build() {
    return null;
  }
}
