package lib4;
public interface Stat<T extends Enum<T>> extends Source<Obs<? super T>> {
  void add(Obs<? super T> o);
  Obs<? super T> get();
  java.util.List<Obs<? super T>> all();
}
