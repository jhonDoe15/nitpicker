package nitpicker.kotlinpsi.mutation;

import static nitpicker.kotlinpsi.syntax.Psi.significantRange;

import nitpicker.kotlinpsi.syntax.Lines;
import org.jetbrains.kotlin.com.intellij.openapi.util.TextRange;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;

final class Spans {
  private final Lines lines;

  Spans(String text) {
    this.lines = new Lines(text);
  }

  int count() {
    return lines.count();
  }

  int line(int offset) {
    return lines.index(offset) + 1;
  }

  int startLine(PsiElement element) {
    return line(element.getTextRange().getStartOffset());
  }

  int endLine(PsiElement element) {
    return line(Math.max(0, element.getTextRange().getEndOffset() - 1));
  }

  int endLineNotBeforeStart(PsiElement element) {
    int start = element.getTextRange().getStartOffset();
    return line(Math.max(start, element.getTextRange().getEndOffset() - 1));
  }

  int firstLine(PsiElement element) {
    return line(significantRange(element).getStartOffset());
  }

  int lastLine(PsiElement element) {
    return line(Math.max(0, significantRange(element).getEndOffset() - 1));
  }

  int lastLineNotBeforeFirst(PsiElement element) {
    TextRange range = significantRange(element);
    return line(Math.max(range.getStartOffset(), range.getEndOffset() - 1));
  }
}
