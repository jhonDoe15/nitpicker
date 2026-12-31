package lib;

public interface Env {
  <T> @Nullable T get(String key, Class<T> type);
}
