package p;

import com.github.benmanes.caffeine.cache.Cache;
import com.github.benmanes.caffeine.cache.Caffeine;
import java.time.Duration;
import org.springframework.stereotype.Service;

@Service
class Caches {
  private final Cache<String, String> names = Caffeine.newBuilder().build();
  private final Cache<String, String> counted = Caffeine.newBuilder().recordStats().build();
  private final Cache<String, String> small = Caffeine.newBuilder().maximumSize(1000).build();
  private final Cache<String, String> shortLived = Caffeine.newBuilder().expireAfterWrite(Duration.ofMinutes(5)).build();
  private final Cache<String, String> cleaned = Caffeine.newBuilder().build();

  void remember(String id, String name) {
    names.put(id, name);
    counted.put(id, name);
    small.put(id, name);
    shortLived.put(id, name);
    cleaned.put(id, name);
  }

  void forget(String id) {
    cleaned.invalidate(id);
  }
}
