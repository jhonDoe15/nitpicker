package e;

import java.io.Serializable;
import java.util.concurrent.Executor;
import java.util.function.Supplier;

/** Instance ThreadLocal fields; a trailing "reported" comment marks each field ThreadLocalUsage still reports. */
class Owners {
  @interface Managed {}

  /** Every set sits in a try whose finally removes the value: not reported. */
  abstract static class Serializer<C> {
    private final ThreadLocal<C> context = new ThreadLocal<>();

    final String write(Object model) {
      try {
        context.set(build(model));
        return String.valueOf(context.get());
      } finally {
        context.remove();
      }
    }

    final void nested(C value) {
      try {
        try {
          this.context.set(value);
        } catch (RuntimeException e) {
          throw e;
        }
      } finally {
        this.context.set(null);
      }
    }

    abstract C build(Object model);
  }

  /** Removed in a callback, which the file cannot tie to every set; and a field never removed. */
  static class Binder {
    private final ThreadLocal<Object> bindings = new ThreadLocal<>(); // reported
    private final ThreadLocal<Object> other = new ThreadLocal<>(); // reported

    void bind(Object value) {
      bindings.set(value);
      other.set(value);
    }

    class Completion {
      void done() {
        bindings.remove();
      }
    }
  }

  /** The finally clears in a lambda, on another thread, or the set runs in a lambda. */
  static class Later {
    private final ThreadLocal<Object> late = new ThreadLocal<>(); // reported
    private final ThreadLocal<Object> early = new ThreadLocal<>(); // reported

    void run(Executor executor, Object value) {
      try {
        late.set(value);
      } finally {
        executor.execute(() -> late.remove());
      }
      try {
        executor.execute(() -> early.set(value));
      } finally {
        early.remove();
      }
    }
  }

  /** The finally removes a parameter that shadows the field, or another field; a field never set proves nothing. */
  static class Shadowed {
    private final ThreadLocal<Object> context = new ThreadLocal<>(); // reported
    private final ThreadLocal<Object> first = new ThreadLocal<>(); // reported
    private final ThreadLocal<Object> second = new ThreadLocal<>(); // reported

    void run(ThreadLocal<Object> context, Object value) {
      try {
        this.context.set(value);
        first.set(value);
      } finally {
        context.remove();
        second.remove();
      }
    }
  }

  /** Handed out, so a caller may set it without removing it. */
  static class Escaping {
    private final ThreadLocal<Object> handed = new ThreadLocal<>(); // reported

    ThreadLocal<Object> handed() {
      try {
        handed.set(1);
      } finally {
        handed.remove();
      }
      return handed;
    }
  }

  /** An enum has a fixed set of instances: not reported. */
  enum Format {
    SHORT,
    LONG;
    private final ThreadLocal<Object> parser = new ThreadLocal<>();
  }

  /** One instance, held in its own static field: not reported. */
  static final class Registry {
    static final Registry INSTANCE = new Registry();
    private final ThreadLocal<Object> scratch = new ThreadLocal<>();

    private Registry() {}
  }

  /** Created per call by a factory method. */
  static final class Request {
    static final Request EMPTY = new Request();
    private final ThreadLocal<Object> user = new ThreadLocal<>(); // reported

    private Request() {}

    static Request create(Object user) {
      Request request = new Request();
      request.user.set(user);
      return request;
    }
  }

  /** Annotated, so a framework may create it. */
  @Managed
  static final class Bean {
    static final Bean INSTANCE = new Bean();
    private final ThreadLocal<Object> cache = new ThreadLocal<>(); // reported

    private Bean() {}
  }

  /** Serializable, so reading one back creates another instance. */
  static final class Settings implements Serializable {
    static final Settings INSTANCE = new Settings();
    private final ThreadLocal<Object> scratch = new ThreadLocal<>(); // reported

    private Settings() {}
  }

  /** A nested subclass may call the private constructor. */
  static class Base {
    static final Base INSTANCE = new Base();
    private final ThreadLocal<Object> scratch = new ThreadLocal<>(); // reported

    private Base() {}

    static final class Child extends Base {}
  }

  /** No instance in the file: a framework or reflection makes them. */
  static final class Hidden {
    private final ThreadLocal<Object> scratch = new ThreadLocal<>(); // reported

    private Hidden() {}
  }

  /** An initial value: a get outside the paired try stores one that nothing removes. */
  static class Primed {
    private final ThreadLocal<StringBuilder> buffer = new ThreadLocal<StringBuilder>() { // reported
      @Override
      protected StringBuilder initialValue() {
        return new StringBuilder();
      }
    };

    String append(String text) {
      return buffer.get().append(text).toString();
    }

    void run(StringBuilder start, Runnable work) {
      try {
        buffer.set(start);
        work.run();
      } finally {
        buffer.remove();
      }
    }
  }

  /** Paired in its class, but a sibling class of the file sets it and never removes it. */
  static class Holder {
    private final ThreadLocal<Object> slot = new ThreadLocal<>(); // reported

    void run(Object value) {
      try {
        slot.set(value);
      } finally {
        slot.remove();
      }
    }
  }

  static class Leaker {
    void leak(Holder holder) {
      holder.slot.set(new Object());
    }
  }

  /** Not private, so a class of another file may set it. */
  static class Open {
    final ThreadLocal<Object> shared = new ThreadLocal<>(); // reported

    void run(Object value) {
      try {
        shared.set(value);
      } finally {
        shared.remove();
      }
    }
  }

  /** The finally removes the value only on one path. */
  static class Sometimes {
    private final ThreadLocal<Object> pending = new ThreadLocal<>(); // reported

    void run(Object value, boolean failed) {
      try {
        pending.set(value);
      } finally {
        if (failed) {
          pending.remove();
        }
      }
    }
  }

  /** A constructor reference makes a new instance on every call. */
  static final class Pool {
    static final Pool DEFAULT = new Pool();
    static final Supplier<Pool> FRESH = Pool::new;
    private final ThreadLocal<Object> lease = new ThreadLocal<>(); // reported

    private Pool() {}
  }

  /** Its class literal is handed out, so reflection may create more. */
  static final class Plugin {
    static final Plugin INSTANCE = new Plugin();
    static final Class<Plugin> TYPE = Plugin.class;
    private final ThreadLocal<Object> state = new ThreadLocal<>(); // reported

    private Plugin() {}
  }

  /** Two instances, or one in a field that can be replaced. */
  static final class Pair {
    static final Pair LEFT = new Pair();
    static final Pair RIGHT = new Pair();
    private final ThreadLocal<Object> side = new ThreadLocal<>(); // reported

    private Pair() {}
  }

  static final class Swappable {
    static Swappable current = new Swappable();
    private final ThreadLocal<Object> mode = new ThreadLocal<>(); // reported

    private Swappable() {}
  }
}
