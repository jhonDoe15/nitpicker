package nitpicker.designfacts.model;

import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import nitpicker.designfacts.syntax.Nullable;

public final class Relations {
  public final Map<String, TypeInfo> nested = new LinkedHashMap<>();
  public final List<TypeInfo> supers = new ArrayList<>();
  private final List<String> external = new ArrayList<>();
  private @Nullable TypeInfo superclass;
  private boolean linked;

  public boolean startLinking() {
    boolean first = !linked;
    linked = true;
    return first;
  }

  public void extend(TypeInfo parent) {
    superclass = parent;
  }

  public @Nullable TypeInfo superclass() {
    return superclass;
  }

  public void leaveSources(String parent) {
    external.add(parent);
  }

  public boolean leavesSources() {
    return !external.isEmpty();
  }
}
