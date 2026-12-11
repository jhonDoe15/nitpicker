package lib6;
import java.util.List;
public class Nested {
  public static <T extends List<Box<? super T>>> T nested(T value) { return value; }
  public static <T extends List<Box<? super T>>> T fresh() { return null; }
  public static <T extends Object & Comparable<T> & List<Box<? super T>>> T both() { return null; }
}
