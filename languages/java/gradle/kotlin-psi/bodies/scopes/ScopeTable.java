package nitpicker.kotlinpsi.bodies.scopes;

import static nitpicker.kotlinpsi.syntax.Psi.m;

import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Deque;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import nitpicker.kotlinpsi.syntax.Frame;
import nitpicker.kotlinpsi.syntax.Nullable;

final class ScopeTable {
  private static final String SUPERTYPES = "supers";

  private final Map<Frame, Integer> ids = new HashMap<>();
  private final Map<Frame, Map<String, Object>> details = new HashMap<>();
  private final List<Frame> frames = new ArrayList<>();

  void describe(Frame frame, Map<String, Object> detail) {
    details.computeIfAbsent(frame, key -> new LinkedHashMap<>()).putAll(detail);
  }

  @Nullable
  Integer id(@Nullable Frame frame) {
    Deque<Frame> unnumbered = new ArrayDeque<>();
    for (Frame outer = frame; outer != null && !ids.containsKey(outer); outer = outer.parent()) {
      unnumbered.push(outer);
    }
    for (Frame outer : unnumbered) {
      ids.put(outer, frames.size());
      frames.add(outer);
    }
    return ids.get(frame);
  }

  List<Object> entries() {
    List<Object> entries = new ArrayList<>();
    for (Frame frame : frames) {
      Map<String, Object> entry = m("id", ids.get(frame), "parent", ids.get(frame.parent()));
      entry.putAll(frame.data());
      entry.remove(SUPERTYPES);
      entry.putAll(details.getOrDefault(frame, Map.of()));
      entries.add(entry);
    }
    return entries;
  }
}
