import java.util.ArrayList;
import java.util.List;
import org.springframework.util.Assert;

class FilledPairs {
  void recorded(List<String> all, boolean strict) {
    List<String> names = all.stream().filter(line -> !line.isEmpty()).toList();
    List<String> sources = new ArrayList<>();
    List<String> errors = new ArrayList<>();
    boolean failed = false;
    for (String name : names) {
      String file = parse(name); if (file == null) { errors.add(name); continue; } sources.add(file);
    }
    if (!errors.isEmpty()) { throw new IllegalStateException(); }
    for (int i = 0; i < sources.size(); i++) {
      use(
          names.get(i),
          sources.get(i));
    }
  }

  void recordedBySize(List<String> all, boolean strict) {
    List<String> names = all.stream().filter(line -> !line.isEmpty()).toList();
    List<String> sources = new ArrayList<>();
    List<String> errors = new ArrayList<>();
    boolean failed = false;
    for (String name : names) {
      String file = parse(name); if (file == null) { errors.add(name); continue; } sources.add(file);
    }
    if (strict || errors.size() > 0) return;
    for (int i = 0; i < sources.size(); i++) {
      use(
          names.get(i),
          sources.get(i));
    }
  }

  void oneEach(List<String> all, boolean strict) {
    List<String> names = all.stream().filter(line -> !line.isEmpty()).toList();
    List<String> sources = new ArrayList<>();
    List<String> errors = new ArrayList<>();
    boolean failed = false;
    for (String name : names) {
      sources.add(parse(name));
    }
    for (int i = 0; i < sources.size(); i++) {
      use(
          names.get(i),
          sources.get(i));
    }
  }

  void otherBranchEnds(List<String> all, boolean strict) {
    List<String> names = all.stream().filter(line -> !line.isEmpty()).toList();
    List<String> sources = new ArrayList<>();
    List<String> errors = new ArrayList<>();
    boolean failed = false;
    for (String name : names) {
      if (name == null) { return; } else { sources.add(parse(name)); }
    }
    for (int i = 0; i < sources.size(); i++) {
      use(
          names.get(i),
          sources.get(i));
    }
  }

  void otherBranchExits(List<String> all, boolean strict) {
    List<String> names = all.stream().filter(line -> !line.isEmpty()).toList();
    List<String> sources = new ArrayList<>();
    List<String> errors = new ArrayList<>();
    boolean failed = false;
    for (String name : names) {
      if (name == null) { System.exit(1); } else { sources.add(parse(name)); }
    }
    for (int i = 0; i < sources.size(); i++) {
      use(
          names.get(i),
          sources.get(i));
    }
  }

  void otherBranchRecorded(List<String> all, boolean strict) {
    List<String> names = all.stream().filter(line -> !line.isEmpty()).toList();
    List<String> sources = new ArrayList<>();
    List<String> errors = new ArrayList<>();
    boolean failed = false;
    for (String name : names) {
      String file = parse(name); if (file != null) { sources.add(file); } else { errors.add(name); }
    }
    if (!errors.isEmpty()) { throw new IllegalStateException(); }
    for (int i = 0; i < sources.size(); i++) {
      use(
          names.get(i),
          sources.get(i));
    }
  }

  void innerLoopSkips(List<String> all, boolean strict) {
    List<String> names = all.stream().filter(line -> !line.isEmpty()).toList();
    List<String> sources = new ArrayList<>();
    List<String> errors = new ArrayList<>();
    boolean failed = false;
    for (String name : names) {
      for (String part : name.split("")) { if (part.isEmpty()) continue; use(part, name); } sources.add(name);
    }
    for (int i = 0; i < sources.size(); i++) {
      use(
          names.get(i),
          sources.get(i));
    }
  }

  void measuredAfter(List<String> all, boolean strict) {
    List<String> names = all;
    List<String> sources = new ArrayList<>();
    List<String> errors = new ArrayList<>();
    boolean failed = false;
    for (String name : names) {
      String file = parse(name); if (file == null) { continue; } sources.add(file);
    }
    if (sources.size() != names.size()) return;
    for (int i = 0; i < sources.size(); i++) {
      use(
          names.get(i),
          sources.get(i));
    }
  }

  void shorterLeaves(List<String> all, boolean strict) {
    List<String> names = all;
    List<String> sources = new ArrayList<>();
    List<String> errors = new ArrayList<>();
    boolean failed = false;
    for (String name : names) {
      String file = parse(name); if (file == null) { continue; } sources.add(file);
    }
    if (sources.size() < names.size()) return;
    for (int i = 0; i < sources.size(); i++) {
      use(
          names.get(i),
          sources.get(i));
    }
  }

  void shorterLeavesTurned(List<String> all, boolean strict) {
    List<String> names = all;
    List<String> sources = new ArrayList<>();
    List<String> errors = new ArrayList<>();
    boolean failed = false;
    for (String name : names) {
      String file = parse(name); if (file == null) { continue; } sources.add(file);
    }
    if (names.size() > sources.size()) return;
    for (int i = 0; i < sources.size(); i++) {
      use(
          names.get(i),
          sources.get(i));
    }
  }

  void measuredAround(List<String> all, boolean strict) {
    List<String> names = all;
    List<String> sources = new ArrayList<>();
    List<String> errors = new ArrayList<>();
    boolean failed = false;
    for (String name : names) {
      String file = parse(name); if (file == null) { continue; } sources.add(file);
    }
    if (sources.size() == names.size())
    for (int i = 0; i < sources.size(); i++) {
      use(
          names.get(i),
          sources.get(i));
    }
  }

  void measuredElse(List<String> all, boolean strict) {
    List<String> names = all;
    List<String> sources = new ArrayList<>();
    List<String> errors = new ArrayList<>();
    boolean failed = false;
    for (String name : names) {
      String file = parse(name); if (file == null) { continue; } sources.add(file);
    }
    if (sources.size() != names.size()) { use("", ""); } else
    for (int i = 0; i < sources.size(); i++) {
      use(
          names.get(i),
          sources.get(i));
    }
  }

  void stated(List<String> all, boolean strict) {
    List<String> names = all;
    List<String> sources = new ArrayList<>();
    List<String> errors = new ArrayList<>();
    boolean failed = false;
    for (String name : names) {
      String file = parse(name); if (file == null) { continue; } sources.add(file);
    }
    assert sources.size() == names.size();
    for (int i = 0; i < sources.size(); i++) {
      use(
          names.get(i),
          sources.get(i));
    }
  }

  void checkedArgument(List<String> all, boolean strict) {
    List<String> names = all;
    List<String> sources = new ArrayList<>();
    List<String> errors = new ArrayList<>();
    boolean failed = false;
    for (String name : names) {
      String file = parse(name); if (file == null) { continue; } sources.add(file);
    }
    Assert.isTrue(sources.size() == names.size());
    for (int i = 0; i < sources.size(); i++) {
      use(
          names.get(i),
          sources.get(i));
    }
  }

  void emptyAround(List<String> all, boolean strict) {
    List<String> names = all;
    List<String> sources = new ArrayList<>();
    List<String> errors = new ArrayList<>();
    boolean failed = false;
    for (String name : names) {
      String file = parse(name); if (file == null) { errors.add(name); continue; } sources.add(file);
    }
    if (errors.isEmpty() && strict)
    for (int i = 0; i < sources.size(); i++) {
      use(
          names.get(i),
          sources.get(i));
    }
  }

  void emptyElse(List<String> all, boolean strict) {
    List<String> names = all;
    List<String> sources = new ArrayList<>();
    List<String> errors = new ArrayList<>();
    boolean failed = false;
    for (String name : names) {
      String file = parse(name); if (file == null) { errors.add(name); continue; } sources.add(file);
    }
    if (errors.size() != 0) { use("", ""); } else
    for (int i = 0; i < sources.size(); i++) {
      use(
          names.get(i),
          sources.get(i));
    }
  }

  void flagged(List<String> all, boolean strict) {
    List<String> names = all;
    List<String> sources = new ArrayList<>();
    List<String> errors = new ArrayList<>();
    boolean failed = false;
    for (String name : names) {
      String file = parse(name); if (file == null) { failed = true; continue; } sources.add(file);
    }
    if (failed) return;
    for (int i = 0; i < sources.size(); i++) {
      use(
          names.get(i),
          sources.get(i));
    }
  }

  void addedLater(List<String> all, boolean strict) {
    List<String> names = all;
    List<String> sources = new ArrayList<>();
    List<String> errors = new ArrayList<>();
    boolean failed = false;
    for (String name : names) {
      String file = parse(name); if (file == null) { continue; } sources.add(file);
    }
    sources.add("");
    for (int i = 0; i < sources.size(); i++) {
      use(
          names.get(i),
          sources.get(i));
    }
  }

  void silent(List<String> all, boolean strict) {
    List<String> names = all;
    List<String> sources = new ArrayList<>();
    List<String> errors = new ArrayList<>();
    boolean failed = false;
    for (String name : names) {
      String file = parse(name); if (file == null) { continue; } sources.add(file);
    }
    for (int i = 0; i < sources.size(); i++) {
      use(
          names.get(i),
          sources.get(i));
    }
  }

  void silentFiltered(List<String> all, boolean strict) {
    List<String> names = all.stream().filter(line -> !line.isEmpty()).toList();
    List<String> sources = new ArrayList<>();
    List<String> errors = new ArrayList<>();
    boolean failed = false;
    for (String name : names) {
      String file = parse(name); if (file == null) { continue; } sources.add(file);
    }
    for (int i = 0; i < sources.size(); i++) {
      use(
          names.get(i),
          sources.get(i));
    }
  }

  void onlyLogged(List<String> all, boolean strict) {
    List<String> names = all;
    List<String> sources = new ArrayList<>();
    List<String> errors = new ArrayList<>();
    boolean failed = false;
    for (String name : names) {
      String file = parse(name); if (file == null) { errors.add(name); continue; } sources.add(file);
    }
    if (!errors.isEmpty()) { use("", ""); }
    for (int i = 0; i < sources.size(); i++) {
      use(
          names.get(i),
          sources.get(i));
    }
  }

  void wrongTest(List<String> all, boolean strict) {
    List<String> names = all;
    List<String> sources = new ArrayList<>();
    List<String> errors = new ArrayList<>();
    boolean failed = false;
    for (String name : names) {
      String file = parse(name); if (file == null) { errors.add(name); continue; } sources.add(file);
    }
    if (errors.isEmpty()) return;
    for (int i = 0; i < sources.size(); i++) {
      use(
          names.get(i),
          sources.get(i));
    }
  }

  void clearedErrors(List<String> all, boolean strict) {
    List<String> names = all;
    List<String> sources = new ArrayList<>();
    List<String> errors = new ArrayList<>();
    boolean failed = false;
    for (String name : names) {
      String file = parse(name); if (file == null) { errors.add(name); continue; } sources.add(file);
    }
    errors.clear(); if (!errors.isEmpty()) { throw new IllegalStateException(); }
    for (int i = 0; i < sources.size(); i++) {
      use(
          names.get(i),
          sources.get(i));
    }
  }

  void longerAround(List<String> all, boolean strict) {
    List<String> names = all;
    List<String> sources = new ArrayList<>();
    List<String> errors = new ArrayList<>();
    boolean failed = false;
    for (String name : names) {
      String file = parse(name); if (file == null) { continue; } sources.add(file);
    }
    if (sources.size() > names.size())
    for (int i = 0; i < sources.size(); i++) {
      use(
          names.get(i),
          sources.get(i));
    }
  }

  void differentAround(List<String> all, boolean strict) {
    List<String> names = all;
    List<String> sources = new ArrayList<>();
    List<String> errors = new ArrayList<>();
    boolean failed = false;
    for (String name : names) {
      String file = parse(name); if (file == null) { continue; } sources.add(file);
    }
    if (sources.size() != names.size())
    for (int i = 0; i < sources.size(); i++) {
      use(
          names.get(i),
          sources.get(i));
    }
  }

  void flagUnread(List<String> all, boolean strict) {
    List<String> names = all;
    List<String> sources = new ArrayList<>();
    List<String> errors = new ArrayList<>();
    boolean failed = false;
    for (String name : names) {
      String file = parse(name); if (file == null) { failed = true; continue; } sources.add(file);
    }
    for (int i = 0; i < sources.size(); i++) {
      use(
          names.get(i),
          sources.get(i));
    }
  }

  void flagLowered(List<String> all, boolean strict) {
    List<String> names = all;
    List<String> sources = new ArrayList<>();
    List<String> errors = new ArrayList<>();
    boolean failed = false;
    for (String name : names) {
      String file = parse(name); if (file == null) { failed = true; continue; } sources.add(file);
    }
    failed = false; if (failed) return;
    for (int i = 0; i < sources.size(); i++) {
      use(
          names.get(i),
          sources.get(i));
    }
  }

  void oneBranch(List<String> all, boolean strict) {
    List<String> names = all;
    List<String> sources = new ArrayList<>();
    List<String> errors = new ArrayList<>();
    boolean failed = false;
    for (String name : names) {
      String file = parse(name); if (file != null) { sources.add(file); }
    }
    for (int i = 0; i < sources.size(); i++) {
      use(
          names.get(i),
          sources.get(i));
    }
  }

  void oneWaySilent(List<String> all, boolean strict) {
    List<String> names = all;
    List<String> sources = new ArrayList<>();
    List<String> errors = new ArrayList<>();
    boolean failed = false;
    for (String name : names) {
      if (name.isEmpty()) continue; String file = parse(name); if (file == null) { errors.add(name); continue; } sources.add(file);
    }
    if (!errors.isEmpty()) { throw new IllegalStateException(); }
    for (int i = 0; i < sources.size(); i++) {
      use(
          names.get(i),
          sources.get(i));
    }
  }

  void nextGroup(List<List<String>> groups) {
    outer:
    for (List<String> group : groups) {
      List<String> names = group;
      List<String> sources = new ArrayList<>(names.size());
      for (String name : names) {
        if (name.isEmpty()) continue outer;
        sources.add(name);
      }
      for (int i = 0; i < sources.size(); i++) {
        use(
            names.get(i),
            sources.get(i));
      }
    }
  }

  void nextNameFromInside(List<String> names) {
    List<String> sources = new ArrayList<>();
    outer:
    for (String name : names) {
      for (String part : name.split("")) {
        if (part.isEmpty()) continue outer;
      }
      sources.add(name);
    }
    for (int i = 0; i < sources.size(); i++) {
      use(
          names.get(i),
          sources.get(i));
    }
  }

  void startsFull(List<String> all) {
    List<String> names = all.stream().filter(line -> !line.isEmpty()).toList();
    List<String> sources = new ArrayList<>(List.of("header"));
    for (String name : names) {
      sources.add(name);
    }
    for (int i = 0; i < sources.size(); i++) {
      use(
          names.get(i),
          sources.get(i));
    }
  }

  static String parse(String name) { return name; }

  static void use(String left, String right) {}
}
