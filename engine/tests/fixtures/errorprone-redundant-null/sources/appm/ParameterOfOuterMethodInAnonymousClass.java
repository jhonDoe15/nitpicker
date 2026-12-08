package appm;

public class ParameterOfOuterMethodInAnonymousClass {
  void m(String p) {
    new Object() {
      void n() {
        if (p == null) {}
      }
    };
  }
}
