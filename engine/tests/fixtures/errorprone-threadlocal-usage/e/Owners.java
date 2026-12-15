package e;

import java.io.Serializable;
import java.math.BigDecimal;
import java.math.BigInteger;
import java.time.Duration;
import java.util.concurrent.Executor;
import java.util.function.Supplier;

/** Instance ThreadLocal fields; a trailing "reported" comment marks each field ThreadLocalUsage still reports. */
class Owners {
  @interface Curated {}

  @interface Dated {}

  /** Every set sits in a try whose finally clears the value: not reported. */
  static class Stencil<P> {
    private final ThreadLocal<P> palette = new ThreadLocal<>();

    void paint(P start, Runnable stroke) {
      try {
        palette.set(start);
        stroke.run();
      } finally {
        palette.remove();
      }
    }

    P retouch(P value) {
      P before = palette.get();
      try {
        try {
          this.palette.set(value);
        } catch (IllegalStateException e) {
          throw e;
        }
      } finally {
        this.palette.set(null);
      }
      return before;
    }
  }

  /** Cleared in a callback, which the file cannot tie to every set; and a field never cleared. */
  static class Kiln {
    private final ThreadLocal<Duration> glaze = new ThreadLocal<>(); // reported
    private final ThreadLocal<Duration> ash = new ThreadLocal<>(); // reported

    void fire(Duration time) {
      glaze.set(time);
      ash.set(time);
    }

    class Chime {
      void ring() {
        glaze.remove();
      }
    }
  }

  /** The finally clears in a lambda, on another thread, or the set runs in a lambda. */
  static class Lantern {
    private final ThreadLocal<Integer[]> wick = new ThreadLocal<>(); // reported
    private final ThreadLocal<Integer[]> ember = new ThreadLocal<>(); // reported

    void light(Executor executor, Integer[] heat) {
      try {
        wick.set(heat);
      } finally {
        executor.execute(() -> wick.remove());
      }
      try {
        executor.execute(() -> ember.set(heat));
      } finally {
        ember.remove();
      }
    }
  }

  /** The finally clears a parameter that shadows the field, or another field; a field never set proves nothing. */
  static class Echo {
    private final ThreadLocal<char[]> likeness = new ThreadLocal<>(); // reported
    private final ThreadLocal<char[]> quill = new ThreadLocal<>(); // reported
    private final ThreadLocal<char[]> inkwell = new ThreadLocal<>(); // reported

    void answer(ThreadLocal<char[]> likeness, char[] sound) {
      try {
        this.likeness.set(sound);
        quill.set(sound);
      } finally {
        likeness.remove();
        inkwell.remove();
      }
    }
  }

  /** Handed out, so a caller may set it without clearing it. */
  static class Faucet {
    private final ThreadLocal<BigDecimal> drip = new ThreadLocal<>(); // reported

    ThreadLocal<BigDecimal> open() {
      try {
        drip.set(BigDecimal.ONE);
      } finally {
        drip.remove();
      }
      return drip;
    }
  }

  /** An enum has a fixed set of instances: not reported. */
  enum Tide {
    FLOOD,
    EBB;
    private final ThreadLocal<Duration> brine = new ThreadLocal<>();
  }

  /** One instance, held in its own static final field: not reported. */
  static final class Lighthouse {
    static final Lighthouse WARDEN = new Lighthouse();
    private final ThreadLocal<Duration> beam = new ThreadLocal<>();

    private Lighthouse() {}
  }

  /** One instance, held by a private nested class (a lazy holder): not reported. */
  static final class Compass {
    private final ThreadLocal<Duration> heading = new ThreadLocal<>();

    private Compass() {}

    private static final class Pocket {
      static final Compass SOLE = new Compass();
    }

    static Compass get() {
      return Pocket.SOLE;
    }
  }

  /**
   * A harmless annotation on the class, and only comments and clears of final JDK thread-locals of the class before
   * the clear: not reported.
   */
  @SuppressWarnings("unused")
  static class Heron {
    private final ThreadLocal<Duration> plume = new ThreadLocal<>();
    private final ThreadLocal<Duration> wingspan = new ThreadLocal<>();
    private final InheritableThreadLocal<Duration> roost = new InheritableThreadLocal<>(); // reported
    private final ThreadLocal<Duration> nest = ThreadLocal.withInitial(() -> Duration.ZERO);

    void glide(Duration time, Runnable flight) {
      try {
        plume.set(time);
        wingspan.set(time);
        flight.run();
      } finally {
        // landed
        roost.remove();
        this.nest.remove();
        plume.remove();
        wingspan.set(/* landed */ null);
      }
    }
  }

  /** The holder class is not private, so another class may count on more instances. */
  static final class Sextant {
    private final ThreadLocal<Duration> tilt = new ThreadLocal<>(); // reported

    private Sextant() {}

    static final class Case {
      static final Sextant SOLE = new Sextant();
    }
  }

  /** Created per call by a factory method. */
  static final class Voucher {
    static final Voucher BLANK = new Voucher();
    private final ThreadLocal<BigInteger> berth = new ThreadLocal<>(); // reported

    private Voucher() {}

    static Voucher punch(BigInteger number) {
      Voucher voucher = new Voucher();
      voucher.berth.set(number);
      return voucher;
    }
  }

  /** Annotated, so a framework may create it. */
  @Curated
  static final class Statue {
    static final Statue SOLE = new Statue();
    private final ThreadLocal<Duration> dust = new ThreadLocal<>(); // reported

    private Statue() {}
  }

  /** An annotated private constructor, which a framework or generated code may call. */
  static final class Fossil {
    static final Fossil SAMPLE = new Fossil(0);
    private final ThreadLocal<Duration> stratum = new ThreadLocal<>(); // reported

    @Dated
    private Fossil(int age) {}
  }

  /** Serializable, so reading one back creates another instance. */
  static final class Postcard implements Serializable {
    static final Postcard SOLE = new Postcard();
    private final ThreadLocal<Duration> crease = new ThreadLocal<>(); // reported

    private Postcard() {}
  }

  /** A nested subclass may call the private constructor. */
  static class Tower {
    static final Tower SOLE = new Tower();
    private final ThreadLocal<Duration> chimes = new ThreadLocal<>(); // reported

    private Tower() {}

    static final class Annex extends Tower {}
  }

  /** No instance in the file: a framework or reflection makes them. */
  static final class Vault {
    private final ThreadLocal<Duration> combo = new ThreadLocal<>(); // reported

    private Vault() {}
  }

  /** An initial value: a get outside the paired try stores one that nothing clears. */
  static class Loom {
    private final ThreadLocal<StringBuilder> weave = new ThreadLocal<StringBuilder>() { // reported
      @Override
      protected StringBuilder initialValue() {
        return new StringBuilder();
      }
    };

    String knot(String yarn) {
      return weave.get().append(yarn).toString();
    }

    void spin(StringBuilder start, Runnable work) {
      try {
        weave.set(start);
        work.run();
      } finally {
        weave.remove();
      }
    }
  }

  /** Paired in its class, but a sibling class of the file sets it and never clears it. */
  static class Burrow {
    private final ThreadLocal<Duration> egg = new ThreadLocal<>(); // reported

    void hatch(Duration time) {
      try {
        egg.set(time);
      } finally {
        egg.remove();
      }
    }
  }

  static class Cuckoo {
    void lay(Burrow burrow) {
      burrow.egg.set(Duration.ZERO);
    }
  }

  /** Not private, so a class of another file may set it. */
  static class Porch {
    final ThreadLocal<Duration> chair = new ThreadLocal<>(); // reported

    void sit(Duration time) {
      try {
        chair.set(time);
      } finally {
        chair.remove();
      }
    }
  }

  /** The finally clears the value only on one path. */
  static class Wicket {
    private final ThreadLocal<Duration> hinge = new ThreadLocal<>(); // reported

    void swing(Duration time, boolean stuck) {
      try {
        hinge.set(time);
      } finally {
        if (stuck) {
          hinge.remove();
        }
      }
    }
  }

  /** The finally may leave before it clears the value. */
  static class Ferry {
    private final ThreadLocal<Duration> cargo = new ThreadLocal<>(); // reported

    void cross(Duration time, boolean rough) {
      try {
        cargo.set(time);
      } finally {
        if (rough) {
          return;
        }
        cargo.remove();
      }
    }
  }

  /** An inheritable value: a thread started inside the try keeps a copy the finally never clears. */
  static class Heirloom {
    private final InheritableThreadLocal<Duration> crest = new InheritableThreadLocal<>(); // reported

    void pass(Duration time, Executor heirs, Runnable task) {
      try {
        crest.set(time);
        heirs.execute(task);
      } finally {
        crest.remove();
      }
    }
  }

  /** A constructor reference makes a new instance on every call. */
  static final class Hive {
    static final Hive QUEEN = new Hive();
    static final Supplier<Hive> SWARM = Hive::new;
    private final ThreadLocal<Duration> honey = new ThreadLocal<>(); // reported

    private Hive() {}
  }

  /** Its class literal is handed out, so reflection may create more. */
  static final class Comet {
    static final Comet SOLE = new Comet();
    static final Class<Comet> KIND = Comet.class;
    private final ThreadLocal<Duration> coma = new ThreadLocal<>(); // reported

    private Comet() {}
  }

  /** Two instances, or one in a field that can be replaced. */
  static final class Twins {
    static final Twins EAST = new Twins();
    static final Twins WEST = new Twins();
    private final ThreadLocal<Duration> mood = new ThreadLocal<>(); // reported

    private Twins() {}
  }

  static final class Breeze {
    static Breeze prevailing = new Breeze();
    private final ThreadLocal<Duration> gust = new ThreadLocal<>(); // reported

    private Breeze() {}
  }

  /** A generated getter on the field, or on its class, hands the value out. */
  static class Greenhouse {
    @lombok.Getter private final ThreadLocal<Duration> sprout = new ThreadLocal<>(); // reported

    void water(Duration time, Runnable drip) {
      try {
        sprout.set(time);
        drip.run();
      } finally {
        sprout.remove();
      }
    }
  }

  @lombok.Data
  static class Gazebo {
    private final ThreadLocal<Duration> vine = new ThreadLocal<>(); // reported

    void climb(Duration time, Runnable twist) {
      try {
        vine.set(time);
        twist.run();
      } finally {
        vine.remove();
      }
    }
  }

  /** One instance, but an annotated field may let a framework copy it. */
  static final class Easel {
    static final Easel SOLE = new Easel();
    @Dated private final Duration awning = Duration.ZERO;
    private final ThreadLocal<Duration> mural = new ThreadLocal<>(); // reported

    private Easel() {}
  }

  /** A call before the clear in the finally may throw and skip it. */
  static class Garland {
    private final ThreadLocal<Duration> bloom = new ThreadLocal<>(); // reported

    void hang(Duration time, AutoCloseable out) throws Exception {
      try {
        bloom.set(time);
      } finally {
        out.close();
        bloom.remove();
      }
    }
  }

  /** An earlier clear that may throw: a lookup, a field that may be null, a parameter, or a subclass. */
  static class Sluice {
    private final ThreadLocal<Duration> reed = new ThreadLocal<>(); // reported
    private final ThreadLocal<Duration> silt = new ThreadLocal<>(); // reported
    private final ThreadLocal<Duration> eddy = new ThreadLocal<>(); // reported
    private final ThreadLocal<Duration> foam = new ThreadLocal<>(); // reported
    private ThreadLocal<Duration> spillway;
    private final Ripple ripple = new Ripple(); // reported
    private final ThreadLocal<Duration> brook = new ThreadLocal<>(); // reported

    static final class Ripple extends ThreadLocal<Duration> {
      @Override
      public void remove() {
        throw new IllegalStateException();
      }
    }

    private ThreadLocal<Duration> channel() {
      return brook;
    }

    void open(Duration time, ThreadLocal<Duration> inlet) {
      try {
        reed.set(time);
      } finally {
        channel().remove();
        reed.remove();
      }
      try {
        silt.set(time);
      } finally {
        spillway.remove();
        silt.remove();
      }
      try {
        eddy.set(time);
      } finally {
        inlet.remove();
        eddy.remove();
      }
      try {
        foam.set(time);
      } finally {
        ripple.remove();
        foam.remove();
      }
    }
  }
}
