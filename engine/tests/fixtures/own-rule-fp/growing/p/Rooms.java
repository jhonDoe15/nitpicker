package p;

import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.ConcurrentHashMap;
import org.springframework.stereotype.Service;

@Service
class Rooms {
  private final Map<String, Set<String>> members = new ConcurrentHashMap<>();
  private final Map<String, Integer> open = new ConcurrentHashMap<>();
  private final Map<String, List<String>> messages = new ConcurrentHashMap<>();
  private final Map<String, Integer> visits = new ConcurrentHashMap<>();
  private final Map<Class<?>, String> labels = new ConcurrentHashMap<>();

  void join(String room, String user) {
    members.computeIfAbsent(room, key -> new HashSet<>()).add(user);
    open.merge(room, 1, Integer::sum);
  }

  void leave(String room, String user) {
    members.computeIfPresent(room, (key, users) -> {
      users.remove(user);
      return users.isEmpty() ? null : users;
    });
    open.compute(room, (key, count) -> count == null || count == 1 ? null : count - 1);
  }

  void remember(String room, String message) {
    messages.computeIfAbsent(room, key -> new ArrayList<>()).add(message);
  }

  void trim(String room) {
    messages.computeIfPresent(room, (key, lines) -> new ArrayList<>(lines.subList(lines.size() / 2, lines.size())));
  }

  void visit(String room) {
    visits.compute(room, (key, count) -> count == null ? 1 : count + 1);
  }

  String label(Class<?> type) {
    return labels.computeIfAbsent(type, Class::getSimpleName);
  }
}
