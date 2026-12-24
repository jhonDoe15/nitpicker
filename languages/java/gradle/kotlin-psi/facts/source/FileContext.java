package nitpicker.kotlinpsi.facts.source;

import java.util.HashSet;
import java.util.List;
import java.util.Set;
import nitpicker.kotlinpsi.input.ParsedSource;
import nitpicker.kotlinpsi.syntax.Lines;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.name.Name;
import org.jetbrains.kotlin.psi.KtFile;
import org.jetbrains.kotlin.psi.KtImportDirective;
import org.jetbrains.kotlin.resolve.ImportPath;

public final class FileContext {
  private static final List<String> LOCATOR_PACKAGES =
      List.of(
          "org.koin.",
          "com.google.inject.",
          "jakarta.enterprise.",
          "javax.enterprise.",
          "javax.naming.",
          "org.springframework.jndi.");

  private final ParsedSource source;
  private final Lines lines;
  private final boolean locators;

  public FileContext(ParsedSource source) {
    this.source = source;
    this.lines = new Lines(source.text());
    this.locators = !source.test() && LOCATOR_PACKAGES.stream().anyMatch(source.text()::contains);
  }

  public KtFile file() {
    return source.file();
  }

  public String text() {
    return source.text();
  }

  public boolean isTest() {
    return source.test();
  }

  public boolean hasLocators() {
    return locators;
  }

  public int lineOf(int offset) {
    return lines.index(offset) + 1;
  }

  public int startLine(PsiElement element) {
    return lineOf(element.getTextRange().getStartOffset());
  }

  public int nameLine(PsiElement element) {
    return lineOf(element.getTextOffset());
  }

  public Set<String> namesOf(String qualified) {
    Set<String> names = new HashSet<>();
    names.add(qualified.substring(qualified.lastIndexOf('.') + 1));
    for (KtImportDirective directive : file().getImportDirectives()) {
      ImportPath path = directive.getImportPath();
      Name alias = path.getAlias();
      if (alias != null && qualified.equals(path.getFqName().asString())) {
        names.add(alias.asString());
      }
    }
    return names;
  }
}
