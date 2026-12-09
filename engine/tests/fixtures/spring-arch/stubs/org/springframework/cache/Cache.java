package org.springframework.cache;

public interface Cache {
  void put(Object key, Object value);
}
