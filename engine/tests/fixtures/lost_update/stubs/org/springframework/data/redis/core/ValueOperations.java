package org.springframework.data.redis.core;

import java.time.Duration;

public interface ValueOperations<K, V> {
    Boolean setIfAbsent(K key, V value, Duration time);
}
