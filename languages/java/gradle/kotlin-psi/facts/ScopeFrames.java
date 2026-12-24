package nitpicker.kotlinpsi.facts;

import static nitpicker.kotlinpsi.syntax.Psi.m;

import nitpicker.kotlinpsi.bodies.Bodies;
import nitpicker.kotlinpsi.facts.declare.Classes;
import nitpicker.kotlinpsi.facts.declare.FrameData;
import nitpicker.kotlinpsi.facts.declare.Functions;
import nitpicker.kotlinpsi.facts.lifetimes.Shields;
import nitpicker.kotlinpsi.facts.source.Collected;
import nitpicker.kotlinpsi.facts.source.FileContext;
import nitpicker.kotlinpsi.facts.tree.Frames;
import nitpicker.kotlinpsi.syntax.Frame;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.psi.KtClassInitializer;
import org.jetbrains.kotlin.psi.KtClassOrObject;
import org.jetbrains.kotlin.psi.KtEnumEntry;
import org.jetbrains.kotlin.psi.KtForExpression;
import org.jetbrains.kotlin.psi.KtLambdaExpression;
import org.jetbrains.kotlin.psi.KtLoopExpression;
import org.jetbrains.kotlin.psi.KtNamedFunction;
import org.jetbrains.kotlin.psi.KtObjectDeclaration;
import org.jetbrains.kotlin.psi.KtPropertyAccessor;
import org.jetbrains.kotlin.psi.KtSecondaryConstructor;

final class ScopeFrames {
  private final FileContext context;
  private final Classes classes;
  private final Functions functions;
  private final Bodies bodies;

  ScopeFrames(FileContext context, Collected collected, Bodies bodies) {
    this.context = context;
    this.classes = new Classes(context, collected);
    this.functions = new Functions(context, collected, new Shields(context.file())::coversBody);
    this.bodies = bodies;
  }

  @Nullable
  Frame open(PsiElement element, @Nullable Frame outer) {
    if (element instanceof KtClassOrObject klass) {
      return isLiteral(klass) ? Classes.literal(klass, outer) : classes.declare(klass, outer);
    }
    if (element instanceof KtClassInitializer) {
      return new Frame(outer, m("k", "init"));
    }
    if (element instanceof KtLambdaExpression lambda) {
      Frame inner = new Frame(outer, FrameData.lambdaData(lambda, context));
      bodies.lambda(lambda, inner);
      bodies.iterable(inner, lambda);
      return inner;
    }
    return element instanceof KtLoopExpression loop ? loop(loop, outer) : function(element, outer);
  }

  private static boolean isLiteral(KtClassOrObject klass) {
    return klass instanceof KtEnumEntry
        || (klass instanceof KtObjectDeclaration object && object.isObjectLiteral());
  }

  private Frame loop(KtLoopExpression loop, @Nullable Frame outer) {
    Frame inner = new Frame(outer, FrameData.loopData(loop));
    if (loop instanceof KtForExpression each) {
      bodies.loop(each, inner);
    }
    bodies.iterable(inner, loop);
    return inner;
  }

  private @Nullable Frame function(PsiElement element, @Nullable Frame outer) {
    if (element instanceof KtNamedFunction function) {
      Frame inner = functions.declare(function, outer);
      bodies.function(inner, function);
      return inner;
    }
    if (element instanceof KtSecondaryConstructor constructor) {
      return functions.declareConstructor(constructor, outer);
    }
    if (element instanceof KtPropertyAccessor accessor) {
      Frame inner = new Frame(outer, m("k", Frames.FUNCTION, "name", nameOf(accessor)));
      bodies.accessor(accessor, inner);
      return inner;
    }
    return null;
  }

  private static String nameOf(KtPropertyAccessor accessor) {
    String property = accessor.getProperty().getName();
    return accessor.isGetter() ? property : property + ".set";
  }
}
