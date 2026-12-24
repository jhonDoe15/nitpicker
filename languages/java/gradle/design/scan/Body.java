package nitpicker.designfacts.scan;

import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.TreeMap;
import nitpicker.designfacts.model.MethodInfo;
import nitpicker.designfacts.model.TypeInfo;
import nitpicker.designfacts.syntax.Nullable;

public final class Body {
  public record Call(
      MethodInfo target,
      int line,
      @Nullable String receiver,
      boolean cleanup,
      long position,
      List<String> branch) {}

  public static final class CallFact {
    public final Call call;
    public final @Nullable String statement;
    private @Nullable String mutation;

    public CallFact(Call call, @Nullable String statement) {
      this.call = call;
      this.statement = statement;
    }

    public @Nullable String mutation() {
      return mutation;
    }

    public void mutate(@Nullable String how) {
      this.mutation = mutation == null ? how : mutation;
    }
  }

  public record Forward(MethodInfo target, int position) {}

  public static final class Use {
    public final int index;
    public final Set<String> fields = new LinkedHashSet<>();
    public final List<Forward> forwards = new ArrayList<>();
    private boolean opaque;

    private Use(int index) {
      this.index = index;
    }

    public static Use of(MethodInfo method, int index) {
      Use use = new Use(index);
      if (method.body() == null) {
        use.hide();
      }
      return use;
    }

    public boolean isOpaque() {
      return opaque;
    }

    public void hide() {
      this.opaque = true;
    }
  }

  public static final class Read {
    public final TypeInfo type;
    public final int line;
    public final Set<String> fields = new LinkedHashSet<>();
    public final Set<String> decided = new LinkedHashSet<>();

    public Read(TypeInfo type, int line) {
      this.type = type;
      this.line = line;
    }
  }

  public final List<CallFact> calls = new ArrayList<>();
  public final Map<Integer, Use> uses = new TreeMap<>();
  public final Set<String> ownFields = new LinkedHashSet<>();
  public final List<Map<String, Object>> decisions = new ArrayList<>();
  public final Map<String, Read> reads = new LinkedHashMap<>();
  public final Set<MethodInfo> references = new LinkedHashSet<>();
  private @Nullable String returnsField;

  public @Nullable String returnsField() {
    return returnsField;
  }

  public void returns(@Nullable String field) {
    this.returnsField = field;
  }
}
