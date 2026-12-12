package q;

public final class State {
  public static Builder builder(String name) {
    return new Builder();
  }

  public static final class Builder {
    public Builder add(String value) {
      return this;
    }
  }
}
