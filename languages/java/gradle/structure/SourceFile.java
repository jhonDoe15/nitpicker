package nitpicker.structure;

import com.sun.source.tree.CompilationUnitTree;
import com.sun.source.tree.ExpressionTree;
import com.sun.source.tree.Tree;
import com.sun.source.util.SourcePositions;
import java.util.stream.Collectors;

record SourceFile(String path, CompilationUnitTree unit, SourcePositions positions) {
  long startLine(Tree tree) {
    return unit.getLineMap().getLineNumber(positions.getStartPosition(unit, tree));
  }

  long endLine(Tree tree) {
    long start = positions.getStartPosition(unit, tree);
    long last = positions.getEndPosition(unit, tree) - 1;
    return unit.getLineMap().getLineNumber(Math.max(start, last));
  }

  String json() {
    ExpressionTree packageName = unit.getPackageName();
    String imports =
        unit.getImports().stream()
            .filter(declaration -> !declaration.isStatic())
            .map(declaration -> Json.quote(declaration.getQualifiedIdentifier().toString()))
            .collect(Collectors.joining(","));
    return Json.quote(path)
        + ":{\"package\":"
        + Json.quote(packageName == null ? "" : packageName.toString())
        + ",\"imports\":["
        + imports
        + "]}";
  }
}
