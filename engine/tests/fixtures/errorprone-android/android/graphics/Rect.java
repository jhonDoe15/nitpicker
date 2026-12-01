package android.graphics;

public class Rect {
  public int left;
  public int top;
  public int right;
  public int bottom;

  public boolean intersect(int left, int top, int right, int bottom) {
    return false;
  }

  public boolean intersect(Rect other) {
    return false;
  }

  public boolean setIntersect(Rect a, Rect b) {
    return false;
  }
}
