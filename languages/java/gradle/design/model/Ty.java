package nitpicker.designfacts.model;

import nitpicker.designfacts.syntax.Nullable;

public record Ty(@Nullable TypeInfo type, @Nullable String text) {
  public static final Ty UNKNOWN = new Ty(null, null);

  public static Ty of(TypeInfo type) {
    return new Ty(type, type.name.simple());
  }

  public static Ty text(String text) {
    return new Ty(null, text);
  }

  public boolean isArray() {
    return type == null && text != null && text.endsWith("[]");
  }

  public String raw() {
    return text == null ? "" : text.substring(text.lastIndexOf('.') + 1);
  }

  public @Nullable String render() {
    return type != null ? type.id() : text;
  }
}
