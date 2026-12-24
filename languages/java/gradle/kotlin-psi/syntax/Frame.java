package nitpicker.kotlinpsi.syntax;

import java.util.ArrayList;
import java.util.List;
import java.util.Map;

public final class Frame {
  private final @Nullable Frame parent;
  private final Map<String, Object> data;

  public Frame(@Nullable Frame parent, Map<String, Object> data) {
    this.parent = parent;
    this.data = data;
  }

  public @Nullable Frame parent() {
    return parent;
  }

  public Map<String, Object> data() {
    return data;
  }

  public @Nullable Object kind() {
    return data.get("k");
  }

  public @Nullable Frame nearest(String kind) {
    for (Frame frame = this; frame != null; frame = frame.parent) {
      if (kind.equals(frame.kind())) {
        return frame;
      }
    }
    return null;
  }

  public List<Object> chain() {
    List<Object> scopes = new ArrayList<>();
    for (Frame frame = this; frame != null; frame = frame.parent) {
      scopes.add(frame.data);
    }
    return scopes;
  }
}
