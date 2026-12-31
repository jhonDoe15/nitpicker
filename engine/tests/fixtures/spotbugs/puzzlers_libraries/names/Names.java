package names;
import java.util.*;
public class Names {
  public static boolean VERBOSE_ENABLED = false; public static boolean VERBOSE = false; static boolean verbose; static int verbosity; static boolean DEBUG, debug, DEBUG_X, isDebug, trace, TRACE, LOG, log, TEST, test, testing, ENABLED, SILENT, quiet, xVerbosex, warn, info, DEBUG2, debugging, logging, logger, error, assertions;
  static Object debugObject; static String verboseText; static int debugLevel;
  static class I { static boolean verboseX; }
  void a(boolean v) {
    VERBOSE_ENABLED = v;
    VERBOSE = v;
    verbose = v;
    verbosity = 1;
    DEBUG = v;
    debug = v;
    DEBUG_X = v;
    isDebug = v;
    trace = v;
    TRACE = v;
    LOG = v;
    log = v;
    TEST = v;
    test = v;
    testing = v;
    ENABLED = v;
    SILENT = v;
    quiet = v;
    xVerbosex = v;
    warn = v;
    info = v;
    DEBUG2 = v;
    debugging = v;
    logging = v;
    logger = v;
    error = v;
    assertions = v;
    debugObject = this;
    verboseText = "a";
    debugLevel = 3;
    I.verboseX = v;
  }
  int b(int[] p, int[] q) {
    int n = 0;
    for (int h : p) {
      int index = Arrays.binarySearch(q, h);
      assert index >= 0 : "x" + h;
      if (index < 0) {
        continue;
      }
      n++;
    }
    return n;
  }
  int c(int[] q, int h) { int index = Arrays.binarySearch(q, h); assert index >= 0; if (index < 0) return 1; return 2; }
  int d(int[] q, int h) { int index = Arrays.binarySearch(q, h); assert !(index < 0); if (index < 0) return 1; return 2; }
  int e(int[] q, int h) { int index = Arrays.binarySearch(q, h); if (index < 0) return 3; if (index < 0) return 1; return 2; }
  int f(int[] q, int h) { int term; if (h == 3) { term = q.length + h; } else { term = -1; }
    int arr = term;
    if (arr >= 0 && arr < h) { if (term == -1) return 1; return 2; } return 3; }
  int g(int[] q, int h) { int arr = h;
    if (arr >= 0 && arr < 7) { if (h == -1) return 1; return 2; } return 3; }
  int i(int[] q, int h) { int arr = h;
    if (h >= 0) { if (arr == -1) return 1; return 2; } return 3; }
  int j(int[] q, int h) { int arr = h;
    if (h >= 0) { if (arr < 0) return 1; return 2; } return 3; }
  int k(int[] q, int h) { int arr = h;
    if (arr >= 0) { if (arr == -1) return 1; return 2; } return 3; }
}
