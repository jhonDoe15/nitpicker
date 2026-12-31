//! Fields the hardened engine takes to be filled in another way: each case pairs the shape that is no longer
//! reported with a twin that still is (see "Known differences from SpotBugs" in the engine README).
mod spotbugs_run;

use spotbugs_run::{at, lines, lines_with};

const LOOKED_UP: &str = "package u;

import java.lang.invoke.MethodHandles;
import java.lang.invoke.VarHandle;
import java.util.List;
import java.util.concurrent.atomic.AtomicReferenceFieldUpdater;

public class Slots {
  private volatile List updated;
  private List handled;
  private List forgotten;
  private static final AtomicReferenceFieldUpdater<Slots, List> UPDATER =
      AtomicReferenceFieldUpdater.newUpdater(Slots.class, List.class, \"updated\");
  private static final VarHandle HANDLE;

  static {
    try {
      HANDLE = MethodHandles.lookup().findVarHandle(Slots.class, \"handled\", List.class);
    } catch (ReflectiveOperationException e) {
      throw new ExceptionInInitializerError(e);
    }
  }

  int updated() { return updated.size(); }

  int handled() { return handled.size(); }

  int forgotten() { return forgotten.size(); }
}
";

#[test]
fn a_field_handed_to_a_lookup_by_name_may_be_set() {
    let files = [("u/Slots.java", LOOKED_UP)];
    assert_eq!(lines("NP_UNWRITTEN_FIELD", &files), at("Slots.java", &[28]));
    assert_eq!(
        lines_with("NP_UNWRITTEN_FIELD", &files, &["--spotbugs-exact"]),
        at("Slots.java", &[24, 26, 28])
    );
}

const UNKNOWN: &str = "package u;

import java.util.List;
import org.missing.Rings;

public class Events {
  private static final Rings<Event> RINGS = Rings.of((event, value) -> event.filled = value);

  static class Event {
    private List filled;
    private List forgotten;

    int filled() { return filled.size(); }

    int forgotten() { return forgotten.size(); }
  }
}
";

#[test]
fn a_store_on_an_object_of_an_unknown_type_may_set_the_field() {
    let files = [("u/Events.java", UNKNOWN)];
    assert_eq!(lines("NP_UNWRITTEN_FIELD", &files), at("Events.java", &[15]));
}

const LOOPED: &str = "package u;

import java.util.List;

public class Steps {
  protected List<String> steps;

  int run() {
    int total = 0;
    for (String step : this.steps) total += step.length();
    return total;
  }
}
";

#[test]
fn a_loop_over_a_field_of_this_reads_it() {
    let files = [("u/Steps.java", LOOPED)];
    assert_eq!(
        lines("NP_UNWRITTEN_PUBLIC_OR_PROTECTED_FIELD", &files),
        at("Steps.java", &[10])
    );
}
