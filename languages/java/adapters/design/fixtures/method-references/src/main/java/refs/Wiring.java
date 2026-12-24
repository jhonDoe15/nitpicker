package refs;

import java.util.List;
import java.util.function.IntUnaryOperator;
import java.util.function.Supplier;

public class Wiring {
  static final Supplier<Steps> LATER;
  static final List<Runnable> TABLE =
      List.of(Wiring::first, Wiring::first, () -> second(), () -> second(), () -> absent());

  static {
    LATER = null;
  }

  private final Steps steps = new Steps(Wiring::one);

  static void first() {}

  static void second() {}

  static int one(int value) {
    return value;
  }

  static int one(int left, int right) {
    return left + right;
  }

  public Object uses() {
    return List.of(LATER, TABLE);
  }

  public IntUnaryOperator returned() {
    return Wiring::one;
  }

  public Supplier<IntUnaryOperator> returnedByLambda() {
    return () -> {
      return Wiring::one;
    };
  }

  public Object returnedByInnerMethod() {
    return new Supplier<IntUnaryOperator>() {
      @Override
      public IntUnaryOperator get() {
        return Wiring::one;
      }
    };
  }

  public IntUnaryOperator returnedByInitializer() {
    new Object() {
      {
        return Wiring::one;
      }
    };
    return null;
  }

  public Steps passed() {
    return new Steps(Wiring::one);
  }

  public IntUnaryOperator chosen(boolean pick) {
    return pick ? Wiring::one : null;
  }

  public void odd() {
    unknown = Wiring::one;
    Steps wrong = Wiring::one;
    Partial partial = Wiring::one;
    Supplier<Object> none = Task::new;
    Runnable own = this.steps::run;
    Runnable step = steps::run;
  }
}

class Steps {
  Steps(IntUnaryOperator given) {}

  void run() {}
}

interface Task {
  void run();
}

interface Partial extends vendor.Handler {
  int on(int value);
}
