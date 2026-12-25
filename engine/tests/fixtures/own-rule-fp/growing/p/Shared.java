package p;

import java.lang.reflect.Method;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;

final class Shared {
  private static final Map<String, Boolean> HOSTS = new ConcurrentHashMap<>();
  private static final List<String> ACTIONS = new ArrayList<>();
  private static Map<String, Thread> running = new ConcurrentHashMap<>();
  private static final Map<String, Thread> STOPPED = new ConcurrentHashMap<>();
  private static final Map<Class<?>, String> NAMES = new ConcurrentHashMap<>();
  private static final Map<Method, Boolean> CHECKED = new ConcurrentHashMap<>();
  private static final Map<String, Integer> CODES = new ConcurrentHashMap<>();
  private static final Map<String, Runnable> HANDLERS = new ConcurrentHashMap<>();
  private static final Map<String, Integer> SMALL = new ConcurrentHashMap<>();
  private static final Map<Thread.State, Integer> STATES = new ConcurrentHashMap<>();

  static {
    for (String code : List.of("a", "b")) {
      CODES.put(code, code.hashCode());
    }
  }

  static boolean isAddress(String host) {
    return HOSTS.computeIfAbsent(host, name -> name.indexOf(':') >= 0);
  }

  static synchronized void record(String action) {
    ACTIONS.add(action);
  }

  static void start(String id, Thread thread) {
    running.putIfAbsent(id, thread);
    STOPPED.put(id, thread);
  }

  static void cancel(String id) {
    Thread thread = running.get(id);
    if (thread != null) {
      thread.interrupt();
    }
    STOPPED.remove(id);
  }

  static String nameOf(Class<?> type) {
    return NAMES.computeIfAbsent(type, Class::getSimpleName);
  }

  static boolean check(Method method) {
    return CHECKED.computeIfAbsent(method, Method::isVarArgs);
  }

  static void register(String name, Runnable handler) {
    HANDLERS.put(name, handler);
  }

  static void count(String key) {
    if (SMALL.size() < 100) {
      SMALL.merge(key, 1, Integer::sum);
    }
  }

  static void seen(Thread thread) {
    STATES.merge(thread.getState(), 1, Integer::sum);
  }
}
