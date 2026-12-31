package merges;
import java.util.*;
public class Merges {
  static int VERBOSE_I; static char VERBOSE_C; static Boolean VERBOSE_B; static long VERBOSE_L; static String VERBOSE_S; static int[] VERBOSE_A; static Object DEBUGO; static int[] DEBUGA; static String DEBUGS;
  void a(boolean v, int i, String s) {
    VERBOSE_I = i;
    VERBOSE_C = 'c';
    VERBOSE_B = null;
    VERBOSE_L = i;
    VERBOSE_S = s;
    VERBOSE_A = null;
    DEBUGO = null;
    DEBUGA = null;
    DEBUGS = s;
  }
  List<String> l = new ArrayList<>();
  int a1(int d, int st) { int term; if (d == 3) { term = st; } else { term = -1; } int arr = term;
    if (arr >= 0 && arr < 7) { if (term == -1) return 1; return 2; }
    return arr;
  }
  int a2(int d, int st) { int term; if (d == 3) { term = st + 1; } else { term = -1; } int arr = term;
    if (arr >= 0 && arr < 7) { String key; if (term == -1) { key = null; } else { key = "" + term; } l.add(key); }
    return arr;
  }
  int a3(int d, int st) { int term = st; int arr = term;
    if (arr >= 0 && arr < 7) { String key; if (term == -1) { key = null; } else { key = "" + term; } l.add(key); }
    return arr;
  }
  int a4(int d, int st) { int term = st; int arr = term;
    if (arr >= 0) { if (term == -1) return 1; return 2; }
    return 3;
  }
  int a5(int d, int st) { int term; if (d == 3) { term = st; } else { term = 9; } int arr = term;
    if (arr >= 0 && arr < 7) { if (term == -1) return 1; return 2; }
    return arr;
  }
  int a6(int d, int st) { int term; if (d == 3) { term = st; } else { term = -1; } 
    if (term >= 0 && term < 7) { if (term == -1) return 1; return 2; }
    return 3;
  }
  int a7(int d, int st) { int term; if (d == 3) { term = l.size(); } else { term = -1; }  int arr = term;
    if (arr >= 0 && arr < 7) { if (term == -1) return 1; return 2; }
    return 3;
  }
  int a8(int d, int st) { int term; if (d == 3) { term = l.size() - st; } else { term = -1; }  int arr = term;
    if (arr >= 0 && arr < 7) { String key; if (term == -1) { key = null; } else { key = "" + term; } while (l.size() < 3) { l.add(key); } l.add(key); }
    return 3;
  }
  int a9(int d, int st) { int term; if (d == 3) { term = l.size() - st; } else { term = -1; }  int arr = term;
    if (arr >= 0 && arr < l.size()) { final String key; if (term == -1) { key = null; } else { key = "" + term; } while (l.size() <= st) { l.add(key); } Integer q = (Integer) (Object) l.get(st); if (q == null) l.add("1"); else l.add("" + (q + 1)); return 2; }
    return 3;
  }
}
