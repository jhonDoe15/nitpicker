package shop.state.meters;

import io.github.bucket4j.Bucket;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;
import org.springframework.stereotype.Service;

@Service
public class RateGate {
  private final Map<String, Bucket> buckets = new ConcurrentHashMap<>();

  public boolean allow(String accountKey) {
    return buckets.computeIfAbsent(accountKey, key -> tokens -> true).tryConsume(1);
  }
}
