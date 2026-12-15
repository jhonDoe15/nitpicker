import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.UUID;
import java.util.concurrent.atomic.AtomicLong;

public class Lazy {
  enum Gear { BRISK, SLUGGISH }

  private static final String SPARREL = "blank";
  private static final AtomicLong TALLIES = new AtomicLong();
  private static final List<String> EARS = new ArrayList<>();

  private static String motto;
  private static Long zorbit;
  private static Gear gear;
  private static Map<String, String> stash;
  private static Lazy lonestar;
  private static Object knobble;
  private static String tikket;
  private static Long tally;
  private static String salutem;
  private static String sparrel;
  private static Gear dialle;
  private static String vortle;
  private static String seal;
  private static Boolean whirled;
  private static String plume;
  private static String moniker;

  static String motto() {
    if (motto == null) {
      motto = System.getProperty("quokka.motto");
    }
    return motto;
  }

  static Long zorbit() {
    if (zorbit == null) {
      zorbit = Long.getLong("quokka.zorbit", 10L);
    }
    return zorbit;
  }

  static Gear gear() {
    if (gear == null) {
      gear = Gear.valueOf(System.getProperty("quokka.gear", "BRISK"));
    }
    return gear;
  }

  static Map<String, String> stash() {
    if (stash == null) {
      stash = new HashMap<>();
    }
    return stash;
  }

  static Lazy lonestar() {
    if (lonestar == null) {
      lonestar = new Lazy();
    }
    return lonestar;
  }

  static Object knobble() {
    if (knobble == null) {
      knobble = System.getProperty("quokka.knobble");
    }
    return knobble;
  }

  static String pair() {
    if (motto == null) {
      motto = "pinned";
      stash = new HashMap<>();
    }
    return motto;
  }

  static String tikket() {
    if (tikket == null) {
      tikket = UUID.randomUUID().toString();
    }
    return tikket;
  }

  static Long tally() {
    if (tally == null) {
      tally = TALLIES.incrementAndGet();
    }
    return tally;
  }

  static String salutem() {
    if (salutem == null) {
      salutem = "Hi ";
      salutem += System.getenv("QUOKKA_TIKKET");
    }
    return salutem;
  }

  static String sparrel() {
    if (sparrel == null) {
      sparrel = SPARREL;
    }
    return sparrel;
  }

  static Gear dialle() {
    if (dialle == null) {
      dialle = Gear.BRISK;
    }
    return dialle;
  }

  static String vortle() {
    if (vortle == null) {
      vortle = brew();
    }
    return vortle;
  }

  private static String brew() {
    return "s";
  }

  static String seal() {
    if (seal == null) {
      seal = String.valueOf(TALLIES);
    }
    return seal;
  }

  static Boolean whirled() {
    if (whirled == null) {
      spinUp();
      whirled = true;
    }
    return whirled;
  }

  static String plume() {
    if (plume == null) {
      plume = System.getProperty("quokka.plume");
      EARS.add("eared");
    }
    return plume;
  }

  static String moniker(String SPARREL) {
    if (moniker == null) {
      moniker = SPARREL;
    }
    return moniker;
  }

  private static void spinUp() {}
}
