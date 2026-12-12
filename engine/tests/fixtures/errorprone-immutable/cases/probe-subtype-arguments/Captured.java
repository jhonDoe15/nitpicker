import java.util.ArrayList;

class Captured {
  void m(Util.Raw raw, ArrayList<? extends StringBuilder> wild) {
    Util.list(raw);
    Util.list(wild);
  }
}
