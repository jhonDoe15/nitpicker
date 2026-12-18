package io.github.bucket4j;

public interface Bucket {
  boolean tryConsume(long tokens);
}
