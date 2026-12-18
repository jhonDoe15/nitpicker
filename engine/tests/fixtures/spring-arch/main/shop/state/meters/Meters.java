package shop.state.meters;

import io.micrometer.core.instrument.Counter;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.atomic.AtomicLong;
import org.springframework.stereotype.Component;

@Component
public class Meters {
  private final Map<String, Counter> counters = new ConcurrentHashMap<>();
  private final Map<String, String> lastTag = new ConcurrentHashMap<>();
  private final Map<String, ? extends Counter> bounded = new ConcurrentHashMap<>();
  private final List<AtomicLong> sizes = new ArrayList<>();

  public void count(String name, String tag) {
    counters.computeIfAbsent(name + tag, key -> register(key)).increment();
    lastTag.put(name, tag);
    sizes.add(new AtomicLong(tag.length()));
    bounded.remove(tag);
  }

  private Counter register(String key) {
    return () -> {};
  }
}
