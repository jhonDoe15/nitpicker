package nitpicker.kotlinpsi.design.model;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import nitpicker.kotlinpsi.syntax.Lines;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.name.FqName;
import org.jetbrains.kotlin.name.Name;
import org.jetbrains.kotlin.psi.KtFile;
import org.jetbrains.kotlin.psi.KtImportDirective;
import org.jetbrains.kotlin.resolve.ImportPath;

public final class Source {
  private static final String EXTENSION = ".kt";

  public final KtFile psi;
  public final String path;
  public final String pkg;
  public final String stem;
  public final Map<String, String> imports = new HashMap<>();
  public final List<String> stars = new ArrayList<>();
  private final Lines lines;

  public Source(KtFile psi, String path, String text) {
    this.psi = psi;
    this.path = path;
    this.lines = new Lines(text);
    this.pkg = psi.getPackageFqName().asString();
    this.stem = path.substring(path.lastIndexOf('/') + 1, path.length() - EXTENSION.length());
    for (KtImportDirective directive : psi.getImportDirectives()) {
      read(directive.getImportPath());
    }
  }

  private void read(ImportPath target) {
    FqName name = target.getFqName();
    if (target.isAllUnder()) {
      stars.add(name.asString());
      return;
    }
    Name alias = target.getAlias();
    imports.put((alias == null ? name.shortName() : alias).asString(), name.asString());
  }

  public int line(PsiElement element) {
    return lines.index(element.getTextOffset()) + 1;
  }
}
