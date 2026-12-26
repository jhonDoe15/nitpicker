package nitpicker.kotlinpsi.syntax;

import static org.junit.jupiter.api.Assertions.assertEquals;

import nitpicker.kotlinpsi.input.SourceReader;
import nitpicker.kotlinpsi.json.Json;
import org.jetbrains.kotlin.com.intellij.openapi.Disposable;
import org.jetbrains.kotlin.com.intellij.openapi.util.Disposer;
import org.jetbrains.kotlin.psi.KtClass;
import org.jetbrains.kotlin.psi.KtFile;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Test;

class PsiTest {
  private final Disposable disposable = Disposer.newDisposable();

  @AfterEach
  void endTheParser() {
    Disposer.dispose(disposable);
  }

  private KtClass firstClass(String text) {
    KtFile file = new SourceReader(disposable, "").parsed("Broken.kt", text);
    return (KtClass) file.getDeclarations().get(0);
  }

  @Test
  void cutsALongTextAtTheLimit() {
    assertEquals("a b", Psi.clip(" a \n b c ", 3));
    assertEquals("a b c", Psi.clip(" a \n b c ", 5));
  }

  @Test
  void keepsBothHalvesOfACharacterAtTheLimitTogether() {
    assertEquals("ab", Psi.clip("ab😀c", 3));
    assertEquals("ab😀", Psi.clip("ab😀c", 4));
  }

  @Test
  void readsAnArgumentWithoutAValueAsAbsent() {
    KtClass broken = firstClass("@Marked(name = ) class Broken");
    assertEquals(
        "[{\"name\":\"Marked\",\"arguments\":[{\"name\":\"name\"}],\"type\":\"Marked\"}]",
        Json.of(Psi.annotationTexts(broken)));
  }

  @Test
  void leavesTheCommentsAroundAnElementOut() {
    KtClass documented = firstClass("/** Before. */ class A\n/* after */\n");
    assertEquals(15, Psi.significantRange(documented).getStartOffset());
    assertEquals(22, Psi.significantRange(documented.getContainingFile()).getEndOffset());
  }

  @Test
  void takesTheWholeOfAnElementWithoutParts() {
    KtClass type = firstClass("class Leaf");
    assertEquals(6, Psi.significantRange(type.getNameIdentifier()).getStartOffset());
    assertEquals(10, Psi.significantRange(type.getNameIdentifier()).getEndOffset());
  }
}
