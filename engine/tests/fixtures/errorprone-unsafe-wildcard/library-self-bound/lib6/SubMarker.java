package lib6;
public interface SubMarker<S extends SubMarker<S, T>, T> extends Marker {
  static <S extends SubMarker<S, T>, T> S of(Class<S> type) { return null; }
}
