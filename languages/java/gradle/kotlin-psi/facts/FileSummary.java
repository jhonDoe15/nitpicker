package nitpicker.kotlinpsi.facts;

import static nitpicker.kotlinpsi.syntax.Psi.m;

import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import nitpicker.kotlinpsi.bodies.Initializers;
import nitpicker.kotlinpsi.facts.source.Collected;
import nitpicker.kotlinpsi.facts.source.Collected.Kind;
import nitpicker.kotlinpsi.input.ParsedSource;
import org.jetbrains.kotlin.name.Name;
import org.jetbrains.kotlin.psi.KtDeclaration;
import org.jetbrains.kotlin.psi.KtFile;
import org.jetbrains.kotlin.psi.KtImportDirective;
import org.jetbrains.kotlin.psi.KtProperty;
import org.jetbrains.kotlin.resolve.ImportPath;

final class FileSummary {
  private FileSummary() {}

  static Map<String, Object> of(ParsedSource source, Collected collected) {
    KtFile file = source.file();
    List<Object> lookups = collected.of(Kind.LOOKUPS);
    return m(
        "file",
        source.relative(),
        "test",
        source.test(),
        "package",
        file.getPackageFqName().asString(),
        "imports",
        imports(file),
        "classes",
        collected.of(Kind.CLASSES),
        "functions",
        collected.of(Kind.FUNCTIONS),
        "properties",
        collected.of(Kind.PROPERTIES),
        "globals",
        collected.of(Kind.GLOBALS),
        "waits",
        collected.of(Kind.WAITS),
        "timeouts",
        collected.of(Kind.TIMEOUTS),
        "predicates",
        collected.of(Kind.PREDICATES),
        "handlers",
        collected.of(Kind.HANDLERS),
        "updates",
        collected.of(Kind.UPDATES),
        "topLevelProperties",
        topLevelProperties(file),
        "typeAliases",
        collected.of(Kind.TYPE_ALIASES),
        "lookups",
        lookups,
        "typed",
        lookups.isEmpty() ? List.of() : collected.of(Kind.TYPED),
        "calls",
        collected.calls(),
        "references",
        collected.references());
  }

  private static List<Object> topLevelProperties(KtFile file) {
    List<Object> found = new ArrayList<>();
    for (KtDeclaration declaration : file.getDeclarations()) {
      if (declaration instanceof KtProperty property) {
        found.add(
            m(
                "name",
                property.getName(),
                "var",
                property.isVar(),
                "delegated",
                property.hasDelegate(),
                "initializer",
                Initializers.callee(property),
                "argument",
                Initializers.argument(property),
                "spread",
                Initializers.spreads(property)));
      }
    }
    return found;
  }

  private static List<Object> imports(KtFile file) {
    List<Object> imports = new ArrayList<>();
    for (KtImportDirective directive : file.getImportDirectives()) {
      ImportPath path = directive.getImportPath();
      Name alias = path.getAlias();
      imports.add(
          m(
              "path",
              path.getFqName().asString(),
              "alias",
              alias == null ? null : alias.asString(),
              "all",
              path.isAllUnder()));
    }
    return imports;
  }
}
