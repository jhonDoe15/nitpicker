package nitpicker.kotlinpsi.facts.locking;

import java.util.Collections;
import java.util.Map;
import java.util.TreeMap;
import nitpicker.kotlinpsi.facts.tree.Frames;
import nitpicker.kotlinpsi.syntax.Frame;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.name.Name;
import org.jetbrains.kotlin.psi.KtFile;
import org.jetbrains.kotlin.psi.KtImportDirective;
import org.jetbrains.kotlin.resolve.ImportPath;

final class LockHosts {
  static final String SYNCHRONIZED = "synchronized";
  private static final String WITH_LOCK = "withLock";
  private static final Map<String, String> KNOWN =
      Map.of(
          "kotlin.synchronized",
          SYNCHRONIZED,
          "kotlin.concurrent.withLock",
          WITH_LOCK,
          "kotlinx.coroutines.sync.withLock",
          WITH_LOCK);

  private final Map<String, String> kinds =
      new TreeMap<>(Map.of(SYNCHRONIZED, SYNCHRONIZED, WITH_LOCK, WITH_LOCK));

  LockHosts(KtFile file) {
    for (KtImportDirective directive : file.getImportDirectives()) {
      ImportPath path = directive.getImportPath();
      Name name = path.getImportedName();
      String kind = KNOWN.get(path.getFqName().asString());
      if (name != null && kind != null) {
        kinds.put(name.asString(), kind);
      } else if (name != null) {
        kinds.remove(name.asString());
      }
    }
  }

  Map<String, String> kinds() {
    return Collections.unmodifiableMap(kinds);
  }

  @Nullable
  String kindOf(@Nullable Object host) {
    return host == null ? null : kinds.get(host);
  }

  boolean isHeld(@Nullable Frame frame) {
    for (Frame scope = frame; scope != null; scope = scope.parent()) {
      if (Frames.LAMBDA.equals(scope.kind()) && kindOf(scope.data().get("host")) != null) {
        return true;
      }
    }
    return false;
  }
}
