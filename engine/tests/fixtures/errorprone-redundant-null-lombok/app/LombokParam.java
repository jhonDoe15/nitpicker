package app;

public class LombokParam {
  void f(@lombok.NonNull String s) {
    System.out.println(s);
  }
}
