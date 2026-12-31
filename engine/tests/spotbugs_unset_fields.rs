//! Fields the hardened engine takes to be filled in another way: each case pairs the shape that is no longer
//! reported with a twin that still is (see "Known differences from SpotBugs" in the engine README). The last cases are
//! shapes that are always reported.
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
    let forgotten = at("Events.java", &[15]);
    assert_eq!(lines("NP_UNWRITTEN_FIELD", &files), forgotten);
    assert_eq!(
        lines_with("NP_UNWRITTEN_FIELD", &files, &["--spotbugs-exact"]),
        forgotten
    );
}

const NAMED: &str = "package u;

import java.lang.reflect.Field;
import org.missing.FieldUtils;
import org.missing.Fields;

public class Names {
  private static final String NAME = \"constant\";
  private String constant;
  private String declared;
  private String found;
  private String written;
  private String title;

  static void set(Names names, Table table) throws ReflectiveOperationException {
    Names.class.getDeclaredField(NAME).set(names, \"a\");
    names.getClass().getDeclaredField(\"declared\").set(names, \"a\");
    Fields.locate(Names.class, \"found\").set(names, \"a\");
    FieldUtils.writeField(names, \"written\", \"a\", true);
    table.getField(\"title\");
  }

  int constant() { return constant.length(); }

  int declared() { return declared.length(); }

  int found() { return found.length(); }

  int written() { return written.length(); }

  int title() { return title.length(); }
}

class Table {
  void getField(String name) { System.out.println(name); }
}
";

#[test]
fn a_name_in_a_constant_or_beside_a_class_counts_and_one_for_a_method_of_the_project_does_not() {
    let files = [("u/Names.java", NAMED)];
    assert_eq!(lines("NP_UNWRITTEN_FIELD", &files), at("Names.java", &[32]));
    assert_eq!(lines("UWF_UNWRITTEN_FIELD", &files), at("Names.java", &[32]));
}

const FILLED: &str = "package u;

import com.fasterxml.jackson.databind.ObjectMapper;
import javax.persistence.Entity;

class Shop {
  private String name;

  int size() { return name.length(); }
}

@Entity
class Order {
  private String name;

  int size() { return name.length(); }
}

@Deprecated
class Till {
  private String name;

  int size() { return name.length(); }
}

class Reader {
  Shop read(ObjectMapper mapper, String text) { return mapper.readValue(text, Shop.class); }
}
";
const MAPPER: &str = "package com.fasterxml.jackson.databind;

public class ObjectMapper {
  public <T> T readValue(String text, Class<T> type) { throw new IllegalStateException(text + type); }
}
";

#[test]
fn a_framework_may_set_the_fields_of_an_entity_and_of_a_class_read_from_json() {
    let files = [
        ("u/Shop.java", FILLED),
        ("com/fasterxml/jackson/databind/ObjectMapper.java", MAPPER),
    ];
    assert_eq!(lines("NP_UNWRITTEN_FIELD", &files), at("Shop.java", &[23]));
    assert_eq!(
        lines_with("NP_UNWRITTEN_FIELD", &files, &["--spotbugs-exact"]),
        at("Shop.java", &[9, 16, 23])
    );
}

const PARTS: &str = "package u;

class Parts {
  String wired;
  String forgotten;

  int wired() { return wired.length(); }

  int forgotten() { return forgotten.length(); }
}
";
const WIRING: &str = "package u;

final class PartsWiring {
  static void wire(Parts parts) { parts.wired = System.lineSeparator(); }
}
";

#[test]
fn generated_code_may_set_the_field() {
    let files = [("u/Parts.java", PARTS), ("generated/u/PartsWiring.java", WIRING)];
    let context = ["--spotbugs-context-roots", "{root}/generated"];
    assert_eq!(
        lines_with("NP_UNWRITTEN_FIELD", &files, &context),
        at("Parts.java", &[9])
    );
    let exact = [&context[..], &["--spotbugs-exact"]].concat();
    assert_eq!(
        lines_with("NP_UNWRITTEN_FIELD", &files, &exact),
        at("Parts.java", &[7, 9])
    );
}

/// `fixtures/spotbugs-unset-classes` holds `u/PartsFiller.class`, which does `parts.forgotten = "x"`: it stands for a
/// class of another language next to the sources.
#[test]
fn a_class_file_on_the_class_path_may_set_the_field() {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/spotbugs-unset-classes");
    let files = [("u/Parts.java", PARTS)];
    let given = ["--classpath", folder];
    assert_eq!(lines_with("NP_UNWRITTEN_FIELD", &files, &given), at("Parts.java", &[7]));
    let exact = [&given[..], &["--spotbugs-exact"]].concat();
    assert_eq!(
        lines_with("NP_UNWRITTEN_FIELD", &files, &exact),
        at("Parts.java", &[7, 9])
    );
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

const HELD: &str = "package u;

public class Held implements java.io.Serializable {
  private Object first = null;
  private Object second = null;

  @edu.umd.cs.findbugs.annotations.SuppressFBWarnings(\"NP_UNWRITTEN_FIELD\")
  int first() { return first.hashCode(); }

  int second() { return second.hashCode(); }
}
";

#[test]
fn a_suppressed_dereference_still_counts_for_the_field() {
    let files = [("u/Held.java", HELD)];
    assert_eq!(lines("NP_UNWRITTEN_FIELD", &files), at("Held.java", &[10]));
    assert_eq!(lines("UWF_NULL_FIELD", &files), at("Held.java", &[4, 5]));
}
