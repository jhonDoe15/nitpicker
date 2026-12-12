package lib6;
public interface Cons<C extends Marker> {
  void accept(C value);
}
