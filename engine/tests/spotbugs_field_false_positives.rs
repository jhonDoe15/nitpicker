//! Field, exposure and equals findings the hardened engine leaves out: each case pairs the shape that is no longer
//! reported with a twin that still is (see "Known differences from SpotBugs" in the engine README).
mod spotbugs_run;

use spotbugs_run::{at, lines, lines_with};

const VIEWS: &str = "package e;

import java.util.ArrayList;
import java.util.Collection;
import java.util.Collections;

public class Views {
  private final Collection<String> fixed;
  private Collection<String> changed;

  public Views(Collection<String> given) {
    this.fixed = Collections.unmodifiableCollection(given);
    this.changed = Collections.unmodifiableCollection(given);
  }

  void reset() { changed = new ArrayList<>(); }

  public Collection<String> fixed() { return fixed; }

  public Collection<String> changed() { return changed; }
}
";

#[test]
fn a_field_that_only_holds_unmodifiable_views_is_not_exposed() {
    let files = [("e/Views.java", VIEWS)];
    assert_eq!(
        lines("EI_EXPOSE_REP", &files)
            .into_iter()
            .filter(|row| row.1 > 17)
            .collect::<Vec<_>>(),
        at("Views.java", &[20])
    );
}

const RECORDS: &[(&str, &str)] = &[
    (
        "e/Fresh.java",
        "package e;\n\nimport java.util.List;\n\npublic record Fresh(List<String> items) {}\n",
    ),
    (
        "e/Kept.java",
        "package e;\n\nimport java.util.List;\n\npublic record Kept(List<String> items) {}\n",
    ),
    (
        "e/Unbuilt.java",
        "package e;\n\nimport java.util.List;\n\npublic record Unbuilt(List<String> items) {}\n",
    ),
    (
        "e/Looped.java",
        "package e;\n\nimport java.util.List;\n\npublic record Looped(List<String> items) {}\n",
    ),
    (
        "e/Passed.java",
        "package e;\n\nimport java.util.List;\n\npublic record Passed(List<String> items) {}\n",
    ),
    (
        "e/Referenced.java",
        "package e;\n\nimport java.util.List;\n\npublic record Referenced(List<String> items) {}\n",
    ),
    (
        "e/Delegating.java",
        "package e;\n\nimport java.util.List;\n\npublic record Delegating(List<String> items, int size) {\n  public Delegating(List<String> items) { this(items, items.size()); }\n}\n",
    ),
    (
        "e/Sized.java",
        "package e;\n\nimport java.util.List;\n\npublic record Sized(List<String> items, int total) {}\n",
    ),
    (
        "e/Variadic.java",
        "package e;\n\nimport java.util.List;\n\npublic record Variadic(List<String> items, String... rest) {}\n",
    ),
    (
        "e/Listened.java",
        "package e;\n\nimport java.util.List;\n\npublic record Listened(List<String> items) {}\n",
    ),
    (
        "e/Viewed.java",
        "package e;\n\nimport java.util.List;\n\npublic record Viewed(List<String> items) {}\n",
    ),
    (
        "e/Cached.java",
        "package e;\n\nimport java.util.List;\n\npublic record Cached(List<String> items) {}\n",
    ),
    (
        "e/Keeps.java",
        "package e;

import java.util.ArrayList;
import java.util.List;
import java.util.function.Consumer;

class Keeps {
  private final List<String> held = new ArrayList<>();
  Consumer<String> sink;
  List<String> view;

  List<String> readValue(String key) { return held; }

  Object all(String one) {
    List<String> first = new ArrayList<>();
    sink = added -> first.add(added);
    List<String> second = new ArrayList<>();
    view = second.subList(0, 0);
    return List.of(new Listened(first), new Viewed(second), new Cached(readValue(one)));
  }
}
",
    ),
    (
        "e/Copied.java",
        "package e;\n\nimport java.util.Collections;\nimport java.util.List;\n\npublic record Copied(List<String> items) {\n  public Copied { items = Collections.unmodifiableList(List.copyOf(items)); }\n}\n",
    ),
    (
        "e/Checked.java",
        "package e;\n\nimport java.util.List;\n\npublic record Checked(List<String> items) {\n  public Checked {\n    if (items == null) throw new IllegalArgumentException();\n  }\n}\n",
    ),
    (
        "e/Uses.java",
        "package e;

import java.util.ArrayList;
import java.util.List;
import java.util.function.Function;

class Uses {
  private final List<String> held = new ArrayList<>();

  Fresh fresh(String one) {
    List<String> items = new ArrayList<>();
    items.add(one);
    for (String item : items) { one = item; }
    new Fresh(List.of(one));
    new Variadic(items.stream().toList(), one, one);
    new Delegating(List.of(), 0);
    return new Fresh(items);
  }

  Sized sized(String more) {
    List<String> items = new ArrayList<>();
    items.add(more);
    return new Sized(items, items.size());
  }

  Kept kept() { return new Kept(held); }

  void looped(List<String> more) {
    List<String> items = new ArrayList<>();
    for (String one : more) {
      items.add(one);
      new Looped(items);
    }
  }

  Passed passed(List<String> items) {
    List<String> local = new ArrayList<>();
    held.addAll(local);
    return new Passed(local);
  }

  Function<List<String>, Referenced> referenced() { return Referenced::new; }
}
",
    ),
];

#[test]
fn a_record_component_is_reported_once_and_only_when_the_caller_may_keep_it() {
    let mut expected = Vec::new();
    for (file, line) in [
        ("Cached.java", 5),
        ("Listened.java", 5),
        ("Viewed.java", 5),
        ("Checked.java", 6),
        ("Delegating.java", 5),
        ("Kept.java", 5),
        ("Looped.java", 5),
        ("Passed.java", 5),
        ("Referenced.java", 5),
        ("Unbuilt.java", 5),
        ("Variadic.java", 5),
    ] {
        expected.extend(at(file, &[line]));
    }
    expected.sort();
    assert_eq!(lines("EI_EXPOSE_REP", RECORDS), expected);
}

const HANDLES: &str = "package e;

import java.util.List;
import java.util.concurrent.BlockingQueue;
import java.util.concurrent.atomic.AtomicBoolean;

public class Worker {
  private final AtomicBoolean stop;
  private final BlockingQueue<String> queue;
  private final List<String> names;

  public Worker(AtomicBoolean stop,
      BlockingQueue<String> queue,
      List<String> names) {
    this.stop = stop;
    this.queue = queue;
    this.names = names;
  }
}
";

#[test]
fn coordination_handles_are_stored_to_be_shared() {
    let files = [("e/Worker.java", HANDLES)];
    assert_eq!(lines("EI_EXPOSE_REP2", &files), at("Worker.java", &[17]));
    assert_eq!(lines_with("EI_EXPOSE_REP2", &files, &["--spotbugs-exact"]).len(), 3);
}

const PERSISTENCE: [(&str, &str); 6] = [
    (
        "jakarta/persistence/Entity.java",
        "package jakarta.persistence;\n\npublic @interface Entity {}\n",
    ),
    (
        "jakarta/persistence/MappedSuperclass.java",
        "package jakarta.persistence;\n\npublic @interface MappedSuperclass {}\n",
    ),
    (
        "jakarta/persistence/ManyToOne.java",
        "package jakarta.persistence;\n\npublic @interface ManyToOne {}\n",
    ),
    (
        "jakarta/persistence/OneToOne.java",
        "package jakarta.persistence;\n\npublic @interface OneToOne { String mappedBy() default \"\"; }\n",
    ),
    (
        "jakarta/persistence/Transient.java",
        "package jakarta.persistence;\n\npublic @interface Transient {}\n",
    ),
    (
        "jakarta/persistence/Id.java",
        "package jakarta.persistence;\n\npublic @interface Id {}\n",
    ),
];

#[test]
fn added_constants_and_back_references_keep_the_inherited_equals_right() {
    let base = "package e;\n\n@jakarta.persistence.MappedSuperclass\npublic class Base {\n  private int size;\n\n  @Override public boolean equals(Object o) { return o instanceof Base && ((Base) o).size == size; }\n\n  @Override public int hashCode() { return size; }\n}\n";
    let entity = "package e;\n\n@jakarta.persistence.Entity\npublic class Rule extends Base {}\n";
    let mut files = PERSISTENCE.to_vec();
    files.extend([
        ("e/Base.java", base),
        ("e/Rule.java", entity),
        ("e/Constant.java", "package e;\n\npublic class Constant extends Base {\n  final String kind = \"x\";\n}\n"),
        ("e/Chosen.java", "package e;\n\npublic class Chosen extends Base {\n  final String kind;\n\n  Chosen(String kind) { this.kind = kind; }\n}\n"),
        ("e/Computed.java", "package e;\n\npublic class Computed extends Base {\n  final long made = System.nanoTime();\n}\n"),
        ("e/Owned.java", "package e;\n\nimport jakarta.persistence.*;\n\n@Entity\npublic class Owned extends Rule {\n  @ManyToOne Rule owner;\n  @OneToOne(mappedBy = \"x\") Rule peer;\n  @Transient String cache;\n}\n"),
        ("e/Owning.java", "package e;\n\nimport jakarta.persistence.*;\n\n@Entity\npublic class Owning extends Rule {\n  @OneToOne Rule peer;\n}\n"),
        ("e/Plain.java", "package e;\n\nimport jakarta.persistence.*;\n\npublic class Plain extends Base {\n  @ManyToOne Rule owner;\n}\n"),
    ]);
    let mut expected = Vec::new();
    for file in ["Chosen.java", "Computed.java", "Owning.java", "Plain.java"] {
        expected.extend(at(file, &[1]));
    }
    assert_eq!(lines("EQ_DOESNT_OVERRIDE_EQUALS", &files), expected);
}

const SKEW: &str = "package e;

class Skew {
  interface Code {}
  enum Status { OK }
  static class Other {}

  boolean enumAgainstItsInterface(Code code) { return code != Status.OK; }

  boolean openClass(Code code, Other other) { return code == other; }
}
";

#[test]
fn a_comparison_javac_would_refuse_means_the_class_path_is_another_version() {
    let files = [("e/Skew.java", SKEW)];
    assert_eq!(
        lines("EC_UNRELATED_TYPES_USING_POINTER_EQUALITY", &files),
        at("Skew.java", &[10])
    );
    assert_eq!(
        lines_with(
            "EC_UNRELATED_TYPES_USING_POINTER_EQUALITY",
            &files,
            &["--spotbugs-exact"]
        ),
        at("Skew.java", &[8, 10])
    );
}
