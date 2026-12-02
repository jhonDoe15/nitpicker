package demo;

import java.io.IOException;
import java.io.StringReader;
import java.util.List;

public class Flow {
  int chain(int n) {
    if (n < 0) {
      return -1;
    } else if (n == 0) {
      return 0;
    } else if (n < 10) {
      for (int i = 0, j = 1; i < n; i++, j++) {
        if (i == j) {
          continue;
        }
      }
    } else {
      while (n > 100) {
        n /= 2;
      }
    }
    return n;
  }

  String resources(String text) {
    try (StringReader first = new StringReader(text); StringReader second = new StringReader(text)) {
      return String.valueOf(first.read() + second.read());
    } catch (IOException | IllegalStateException failure) {
      return failure.getMessage();
    } finally {
      text = null;
    }
  }

  void loops(List<String> names) {
    int a = 1, b = 2;
    for (String name : names) {
      do {
        a++;
      } while (a < b);
    }
    outer:
    for (;;) {
      break outer;
    }
    synchronized (this) {
      assert a > 0 : "positive";
    }
    ;
  }

  void nestedControl(int n) {
    for (int i = 0; i < n; i++) {
      switch (i) {
        case 0:
          if (i > 1) {
            try {
              n--;
            } catch (RuntimeException e) {
              n++;
            }
          }
          break;
        default:
          break;
      }
    }
  }
}
