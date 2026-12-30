package names;

import java.io.Serializable;
import java.util.List;
import java.util.function.IntFunction;
import other.*;
;

public class Shelf extends @Kept Rack implements Left, Right {
  private int count;

  public Shelf() {
    make().start();
  }

  public int annotated(names.@Kept Rack rack, java.util.Map.@Kept Entry<String, String> entry) {
    return rack.height();
  }

  public void marked(
      List<@Kept ? extends @Kept Rack> above,
      List<? super Rack @Kept []> below,
      List<?> any) {}

  public int nested(Shelf.@Kept Row.Cell cell) {
    return cell.width();
  }

  public Object both(Object value) {
    return (Runnable & Serializable) value;
  }

  public void bothCalled(Object value) {
    ((Runnable & Serializable) value).run();
  }

  public int starImported(Crate crate, Twin twin, other.Twin written) {
    return crate.weigh() + twin.size() + written.size();
  }

  public int inferred(Rack[] racks) {
    IntFunction<Rack> pick = (var index) -> racks[index];
    var first = new Rack();
    for (var rack : racks) {
      rack.height();
    }
    return first.height() + pick.apply(0).height();
  }

  public Object reserved() {
    var made = new var();
    return made;
  }

  public int missing(Absent absent) {
    return absent.size();
  }

  public String added(int extra) {
    var total = count + extra;
    return total.toString();
  }

  private Shelf make() {
    return this;
  }

  static class Row {
    static class Cell {
      int width() {
        return 1;
      }
    }
  }
}

class Rack {
  int height() {
    return 1;
  }
}

class Unreadable extends inner.Part {
  Strings.Part held;

  void use() {
    held.run();
  }
}

class Remote extends vendor.widgets.panel {
  int size() {
    return 1;
  }

  int open() {
    return size() + inherited();
  }
}

interface Top {
  int depth();
}

interface Left extends Top {}

interface Right extends Top {}

@interface Kept {}
;
