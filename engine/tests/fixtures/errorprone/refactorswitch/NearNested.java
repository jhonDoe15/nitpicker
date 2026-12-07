package refactorswitch;

/** A switch inside another switch, statement or expression: Error Prone leaves it alone. */
final class NearNested {
  int out;

  int inStatement(int day, int other) {
    switch (day) {
      case 1 -> {
        switch (other) {
          case 1 -> {
            return 1;
          }
          default -> {
            return 2;
          }
        }
      }
      default -> {
        return 3;
      }
    }
  }

  int inExpression(int day, int other) {
    return switch (day) {
      case 1 -> {
        switch (other) {
          case 1 -> out = 1;
          default -> out = 2;
        }
        yield out;
      }
      default -> 0;
    };
  }

  void inLambdaInStatement(int day) {
    switch (day) {
      case 1 -> {
        Runnable run =
            () -> {
              switch (day) {
                case 1 -> out = 1;
                default -> out = 2;
              }
            };
        run.run();
      }
      default -> out = 3;
    }
  }
}
