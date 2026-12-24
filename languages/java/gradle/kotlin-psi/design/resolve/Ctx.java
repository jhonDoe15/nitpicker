package nitpicker.kotlinpsi.design.resolve;

import nitpicker.kotlinpsi.design.index.Hierarchy;
import nitpicker.kotlinpsi.design.index.Index;
import nitpicker.kotlinpsi.design.index.Members;
import nitpicker.kotlinpsi.design.index.TypeNames;
import nitpicker.kotlinpsi.design.model.Source;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;

public final class Ctx {
  public final Index index;
  public final TypeNames names;
  public final Hierarchy hierarchy;
  public final Members members;
  public final Lambdas lambdas;
  public final Bindings bindings;
  public final Typer typer;
  public final CallResolver calls;
  public final References references;
  public final boolean library;

  public Ctx(Index index, boolean library) {
    this.index = index;
    this.library = library;
    this.names = new TypeNames(index);
    this.hierarchy = new Hierarchy(names, index);
    this.members = new Members(hierarchy);
    this.lambdas = new Lambdas(this);
    this.bindings = new Bindings(this);
    this.typer = new Typer(this);
    this.calls = new CallResolver(this);
    this.references = new References(this);
  }

  public Source sourceOf(PsiElement element) {
    return index.sourceOf(element);
  }
}
