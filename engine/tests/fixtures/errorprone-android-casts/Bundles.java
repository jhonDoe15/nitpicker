import android.os.Bundle;
import android.os.Parcelable;
import android.util.SparseArray;
import java.io.Serializable;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.LinkedList;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;

class Bundles {
  static class Special extends ArrayList<String> implements Parcelable {}

  static class MapParcel extends HashMap<String, String> implements Parcelable {}

  static class MySparse extends SparseArray<String> {}

  static class Builderish implements CharSequence, Serializable {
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

  void casts(Bundle bundle, MyBundle mine) {
    String a = (String) bundle.getSerializable("a");
    Map<String, Integer> b = (Map<String, Integer>) bundle.getSerializable("b");
    HashMap<String, Integer> c = (HashMap<String, Integer>) bundle.getSerializable("c");
    TreeMap<String, Integer> d = (TreeMap<String, Integer>) bundle.getSerializable("d");
    TreeMap e = (TreeMap) bundle.getSerializable("e");
    MapParcel f = (MapParcel) bundle.getSerializable("f");
    Special g = (Special) bundle.getSerializable("g");
    CharSequence h = (CharSequence) bundle.getSerializable("h");
    StringBuilder i = (StringBuilder) bundle.getSerializable("i");
    Builderish j = (Builderish) bundle.getSerializable("j");
    List<String> k = (List<String>) bundle.getSerializable("k");
    ArrayList<String> l = (ArrayList<String>) bundle.getSerializable("l");
    LinkedList<String> m = (LinkedList<String>) bundle.getSerializable("m");
    SparseArray<String> n = (SparseArray<String>) bundle.getSerializable("n");
    MySparse o = (MySparse) bundle.getSerializable("o");
    String[] p = (String[]) bundle.getSerializable("p");
    CharSequence[] q = (CharSequence[]) bundle.getSerializable("q");
    StringBuilder[] r = (StringBuilder[]) bundle.getSerializable("r");
    int[] s = (int[]) bundle.getSerializable("s");
    Integer t = (Integer) bundle.getSerializable("t");
    int u = (int) bundle.getSerializable("u");
    TreeMap<String, Integer> v = (TreeMap<String, Integer>) (bundle.getSerializable("v"));
    TreeMap<String, Integer> w = (TreeMap<String, Integer>) mine.getSerializable("w");
    TreeMap<String, Integer> x = (TreeMap<String, Integer>) bundle.get("x");
    TreeMap<?, ? extends Number> y = (TreeMap<?, ? extends Number>) bundle.getSerializable("y");
    StringBuilder[][] z = (StringBuilder[][]) bundle.getSerializable("z");
    LinkedList<String> typed = (LinkedList<String>) bundle.getSerializable("typed", LinkedList.class);
    Map.Entry<String, String> entry = (Map.Entry<String, String>) bundle.getSerializable("entry");
    Object plain = (Object) bundle.getSerializable("plain");
    TreeMap<String, String> anonymous = (TreeMap<String, String>) new Bundle() {}.getSerializable("anonymous");
  }

  <T extends TreeMap<String, String>, U extends Map<String, String>> void variables(Bundle bundle) {
    T t = (T) bundle.getSerializable("t");
    U u = (U) bundle.getSerializable("u");
  }

  @SuppressWarnings("BundleDeserializationCast")
  void quiet(Bundle bundle) {
    TreeMap<String, Integer> d = (TreeMap<String, Integer>) bundle.getSerializable("d");
  }

  static class MyBundle extends Bundle {}
}
