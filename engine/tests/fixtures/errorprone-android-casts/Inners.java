import android.os.Bundle;
import java.util.TreeMap;

class Inners<X> {
  class Inner {}

  void casts(Bundle bundle) {
    class Local implements CharSequence {
      public int length() {
        return 0;
      }

      public char charAt(int index) {
        return 0;
      }

      public CharSequence subSequence(int start, int end) {
        return this;
      }
    }
    TreeMap<String, Inner> a = (TreeMap<String, Inner>) bundle.getSerializable("a");
    TreeMap<String, Local> b = (TreeMap<String, Local>) bundle.getSerializable("b");
    Local[] c = (Local[]) bundle.getSerializable("c");
  }
}
