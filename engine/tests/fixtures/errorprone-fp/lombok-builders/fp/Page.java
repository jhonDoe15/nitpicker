package fp;

import lombok.Builder;
import lombok.Setter;
import lombok.With;
import lombok.experimental.Accessors;

@Builder
@With
class Page {
  String title;
  int size;
  String _under;
}

@Setter
@Accessors(chain = true)
class Chained {
  String name;
}

class Plain {
  String name;

  Plain rename(String next) {
    return new Plain();
  }
}
