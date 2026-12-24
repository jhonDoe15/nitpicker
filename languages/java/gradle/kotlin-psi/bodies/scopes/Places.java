package nitpicker.kotlinpsi.bodies.scopes;

import static nitpicker.kotlinpsi.syntax.Psi.m;

import java.util.List;
import java.util.Map;
import nitpicker.kotlinpsi.syntax.Frame;
import nitpicker.kotlinpsi.syntax.Lines;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;

public final class Places {
  private final Lines lines;
  private final ScopeTable scopes = new ScopeTable();

  public Places(String text) {
    this.lines = new Lines(text);
  }

  public int lineAt(int offset) {
    return lines.index(offset) + 1;
  }

  public int lineOf(PsiElement element) {
    return lineAt(element.getTextRange().getStartOffset());
  }

  public @Nullable Integer scopeOf(@Nullable Frame frame) {
    return scopes.id(frame);
  }

  public Map<String, Object> entry(PsiElement element, @Nullable Frame frame) {
    return m("line", lineOf(element), "scope", scopeOf(frame));
  }

  public void describe(Frame frame, Map<String, Object> detail) {
    scopes.describe(frame, detail);
  }

  public List<Object> scopes() {
    return scopes.entries();
  }
}
