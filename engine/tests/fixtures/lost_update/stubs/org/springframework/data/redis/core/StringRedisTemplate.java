package org.springframework.data.redis.core;

public class StringRedisTemplate {
    public ValueOperations<String, String> opsForValue() {
        return null;
    }

    public Boolean delete(String key) {
        return true;
    }
}
