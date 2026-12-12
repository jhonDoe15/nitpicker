import java.util.List;
import java.net.URL;
import javax.annotation.Nullable;
import javax.annotation.CheckForNull;
class Ret {
  public @Nullable URL[] urls(boolean main) { if (!main) { return null; } return new URL[0]; }
  @CheckForNull public List<String> names(boolean b) { if (b) { return null; } return List.of(); }
  public java.util.@Nullable List<String> qualified(boolean b) { if (b) { return null; } return List.of(); }
  public List<@Nullable String> inner(boolean b) { if (b) { return null; } return List.of(); }
  public List<String> plain(boolean b) { if (b) { return null; } return List.of(); }
  public List<String> param(@Nullable String s) { if (s == null) { return null; } return List.of(s); }
}
