public class S39SstesNested {
  void log(String s) {}

  void run(Runnable r) {}

  void nested(int day, int hour) {
    switch (day) {
      case 1:
        switch (hour) {
          case 1:
            log("one");
            break;
          default:
            break;
        }
        break;
      default:
        break;
    }
  }

  void insideLambda(int day) {
    switch (day) {
      case 1:
        run(() -> {
          switch (day) {
            case 2:
              log("two");
              break;
          }
        });
        break;
      default:
        break;
    }
  }

  void afterExpressionSwitch(int day) {
    int x = switch (day) {
      case 1 -> {
        switch (day) {
          case 2:
            log("two");
            break;
        }
        yield 1;
      }
      default -> 0;
    };
  }
}
