package corner;

import lombok.AccessLevel;
import lombok.Data;
import lombok.Getter;
import lombok.Value;
import lombok.With;
import lombok.experimental.Accessors;
import lombok.experimental.FieldDefaults;
import org.springframework.stereotype.Component;

@Component
@Getter(AccessLevel.PROTECTED)
@FieldDefaults(level = AccessLevel.PRIVATE, makeFinal = true)
class Coated {
  static int shared;
  int size;
  @Getter(AccessLevel.NONE)
  int hidden;
  @Getter(AccessLevel.PRIVATE)
  int secret;
  @Getter(AccessLevel.PACKAGE)
  int local;
  @Getter
  boolean open;
  @Getter
  boolean isReady;
  @Getter
  boolean is;
  @Getter
  boolean issue;
  @Accessors(fluent = true)
  @Getter
  int fluent;
  int custom;

  protected int getCustom() {
    return custom + 1;
  }

  public int getCustom(int extra) {
    return custom + extra;
  }

  boolean sameAs(Coated other) {
    return other.getSize() == size;
  }
}

@Accessors(fluent = true)
@Data
class Fluent {
  int size;
}

@Value
class Sealed {
  int size;
  @With java.util.List<String> names;
}

@Data
class Loose {
  int size;
  static int count;
}

class Partly {
  @Getter private int shown;
  private int silent;

  int both(Partly other) {
    return other.getShown() + other.silent;
  }
}

@Data
class Busy {
  int size;

  int run() {
    return size + 1;
  }
}

class Boss {
  private final Busy busy = new Busy();

  int asks(Boss other) {
    if (other.busy.run() > 0) {
      return 1;
    }
    return 2;
  }
}
