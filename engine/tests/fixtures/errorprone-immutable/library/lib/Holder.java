package lib;

import com.google.errorprone.annotations.ImmutableTypeParameter;

public class Holder<@ImmutableTypeParameter T> {
  public Holder(T value) {}
}
