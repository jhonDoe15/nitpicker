package follows;
import java.util.*;
abstract class SV { abstract int docID(); abstract int ord() throws java.io.IOException; abstract boolean advance(int i) throws java.io.IOException; abstract int count(); abstract String lookup(int i) throws java.io.IOException; }
public class Follows {
  static boolean X_DEBUG, xDEBUGx, IS_VERBOSE; static int DEBUG_LEVEL; static Object DEBUG_OBJ; static String VERBOSE_S; static int VERBOSITY; static boolean DEBUGGING, D_VERB;
  void a(boolean v, int i, String s) {
    X_DEBUG = v;
    xDEBUGx = v;
    IS_VERBOSE = v;
    DEBUG_LEVEL = i;
    DEBUG_OBJ = s;
    VERBOSE_S = s;
    VERBOSITY = i;
    DEBUGGING = v;
    D_VERB = v;
  }
  SV sv; List<String> l = new ArrayList<>();
  int f(int docID, int st) throws java.io.IOException {
    if (docID > sv.docID()) { sv.advance(docID); }
    int term;
    if (docID == sv.docID()) { term = sv.ord(); } else { term = -1; }
    int arr = term;
    if (arr >= 0 && arr < sv.count()) {
      final String key;
      if (term == -1) { key = null; } else { key = sv.lookup(term); }
      l.add(key);
    }
    return arr;
  }
  int f1(int docID, int st) throws java.io.IOException {
    int term;
    if (docID == 3) { term = sv.ord(); } else { term = -1; }
    int arr = term;
    if (arr >= 0 && arr < 7) { if (term == -1) return 3; return 4; }
    return arr;
  }
  int f2(int docID, int st) throws java.io.IOException {
    int term = sv.ord();
    int arr = term;
    if (arr >= 0 && arr < sv.count()) { if (term == -1) return 3; return 4; }
    return arr;
  }
  int f3(int docID, int st) throws java.io.IOException {
    int term = sv.ord();
    int arr = term;
    if (arr >= 0) { if (term == -1) return 3; return 4; }
    return arr;
  }
  int f4(int docID, int st) throws java.io.IOException {
    int term = sv.ord();
    int arr = term;
    if (arr >= 0) { if (term == -1) return 3; return 4; }
    return 2;
  }
  int f5(int docID, int st) throws java.io.IOException {
    int term = docID + 1;
    int arr = term;
    if (arr >= 0 && arr < sv.count()) { if (term == -1) return 3; return 4; }
    return 2;
  }
  int f6(int docID, int st) throws java.io.IOException {
    int term;
    if (docID == 3) { term = st + 1; } else { term = -1; }
    int arr = term;
    if (arr >= 0 && arr < 7) { if (term == -1) return 3; return 4; }
    return arr;
  }
  int f7(int docID, int st) throws java.io.IOException {
    int term;
    if (docID == 3) { term = st; } else { term = -1; }
    int arr = term;
    if (arr >= 0 && arr < 7) { String key; if (term == -1) { key = null; } else { key = "" + term; } l.add(key); }
    return arr;
  }
  int f8(int docID, int st) throws java.io.IOException {
    int arr = st;
    if (arr >= 0) { while (l.size() <= docID) l.add(null); if (st == -1) { l.add("a"); } }
    return arr;
  }
}
