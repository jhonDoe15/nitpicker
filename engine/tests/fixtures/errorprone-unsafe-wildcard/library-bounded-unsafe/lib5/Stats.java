package lib5;
public interface Stats {
  <T extends Enum<T>, S extends Obs<? super T>> void register(Class<T> type, S observer);
}
