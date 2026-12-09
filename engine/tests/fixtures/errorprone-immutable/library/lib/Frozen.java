package lib;

import com.google.errorprone.annotations.Immutable;

@Immutable
public interface Frozen {
  int value();
}
