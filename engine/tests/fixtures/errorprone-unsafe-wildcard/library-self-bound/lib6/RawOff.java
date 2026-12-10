package lib6;
@SuppressWarnings("rawtypes")
public class RawOff<T extends Comparable> {
  public static RawOff<? super Comparable> of() { return null; }
  public static void take(RawOff<? super Comparable> offset) {}
}
