package passes;

public class Index {
  final int size = 3;

  public boolean knows(String name) {
    return name.length() < size;
  }
}
