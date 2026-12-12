package lib6;
public class Off<T extends Marker> {
  public static Off<? super Marker> of() { return null; }
  public boolean close(Off<? super Marker> offset) { return true; }
}
