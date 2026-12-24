package nitpicker.kotlinpsi.design.judge;

import static nitpicker.kotlinpsi.syntax.Psi.m;

import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Set;
import nitpicker.kotlinpsi.design.judge.Comparisons.Equality;
import nitpicker.kotlinpsi.design.judge.Comparisons.Subject;
import nitpicker.kotlinpsi.design.model.Fun;
import nitpicker.kotlinpsi.design.model.Owner;
import nitpicker.kotlinpsi.design.model.Source;
import nitpicker.kotlinpsi.design.resolve.Ctx;
import nitpicker.kotlinpsi.design.syntax.Ps;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.com.intellij.psi.util.PsiTreeUtil;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtIfExpression;
import org.jetbrains.kotlin.psi.KtWhenCondition;
import org.jetbrains.kotlin.psi.KtWhenConditionInRange;
import org.jetbrains.kotlin.psi.KtWhenConditionIsPattern;
import org.jetbrains.kotlin.psi.KtWhenConditionWithExpression;
import org.jetbrains.kotlin.psi.KtWhenEntry;
import org.jetbrains.kotlin.psi.KtWhenExpression;

public final class Decisions {
  private final class Tally {
    private final List<List<String>> groups = new ArrayList<>();
    private @Nullable Subject subject;
    private @Nullable String text;
    private boolean otherwise;
    private boolean selects;

    private Tally(@Nullable Subject subject) {
      this.subject = subject;
    }

    private boolean accept(Equality found) {
      if (!continues(found)) {
        return false;
      }
      text = found.text();
      subject = subject != null ? subject : comparisons.subject(found.subject());
      return subject != null;
    }

    private boolean continues(Equality found) {
      return text == null || text.equals(found.text());
    }

    private boolean decides() {
      return !groups.isEmpty()
          && (otherwise
              || groups.size() > 1
              || groups.stream().anyMatch(group -> group.size() > 1));
    }
  }

  private final Ctx ctx;
  private final Fun function;
  private final Source source;
  private final Constants constants;
  private final Comparisons comparisons;
  private final List<Object> facts = new ArrayList<>();
  private final Set<KtIfExpression> consumed = new HashSet<>();

  public Decisions(Ctx ctx, Fun function) {
    this.ctx = ctx;
    this.function = function;
    this.source = function.owner.source;
    this.constants = new Constants(ctx);
    this.comparisons = new Comparisons(ctx, constants);
  }

  public List<Object> run() {
    for (PsiElement root : function.roots) {
      decide(root);
      for (PsiElement node :
          PsiTreeUtil.findChildrenOfAnyType(root, KtWhenExpression.class, KtIfExpression.class)) {
        decide(node);
      }
    }
    return facts;
  }

  private void decide(PsiElement node) {
    if (node instanceof KtWhenExpression choice) {
      choice(choice);
    } else if (node instanceof KtIfExpression head && !consumed.contains(head)) {
      emit(head, chain(head));
    }
  }

  private void emit(PsiElement node, Tally tally) {
    if (tally.subject == null || !tally.decides()) {
      return;
    }
    facts.add(
        m(
            "subject",
            tally.subject.id(),
            "groups",
            tally.groups,
            "line",
            source.line(node),
            "otherwise",
            tally.otherwise ? Boolean.TRUE : null,
            "selects",
            tally.selects ? Boolean.TRUE : null));
  }

  private void choice(KtWhenExpression choice) {
    KtExpression subject = choice.getSubjectExpression();
    Subject fixed = subject == null ? null : comparisons.subject(subject);
    if (subject != null && fixed == null) {
      return;
    }
    Tally tally = new Tally(fixed);
    for (KtWhenEntry entry : choice.getEntries()) {
      tally.selects |= fixed != null && YesNo.selects(entry.getExpression());
      if (entry.isElse()) {
        tally.otherwise = true;
      } else if (!arm(entry, fixed, tally)) {
        return;
      }
    }
    emit(choice, tally);
  }

  private boolean arm(KtWhenEntry entry, @Nullable Subject fixed, Tally tally) {
    List<String> group = new ArrayList<>();
    for (KtWhenCondition condition : entry.getConditions()) {
      List<String> found =
          fixed == null ? withoutSubject(condition, tally) : withSubject(condition, fixed);
      if (found == null) {
        return false;
      }
      group.addAll(found);
    }
    tally.groups.add(group);
    return true;
  }

  private @Nullable List<String> withoutSubject(KtWhenCondition condition, Tally tally) {
    Equality found =
        condition instanceof KtWhenConditionWithExpression plain
            ? comparisons.equality(plain.getExpression())
            : null;
    return found != null && tally.accept(found) ? found.constants() : null;
  }

  private @Nullable List<String> withSubject(KtWhenCondition condition, Subject subject) {
    if (condition instanceof KtWhenConditionWithExpression plain) {
      return single(constants.of(plain.getExpression(), subject));
    }
    if (condition instanceof KtWhenConditionInRange range) {
      return range.isNegated() ? null : constants.all(range.getRangeExpression(), subject);
    }
    KtWhenConditionIsPattern pattern = (KtWhenConditionIsPattern) condition;
    return pattern.isNegated() ? null : single(caseOf(pattern, subject));
  }

  private static @Nullable List<String> single(@Nullable String constant) {
    return constant == null ? null : List.of(constant);
  }

  private @Nullable String caseOf(KtWhenConditionIsPattern pattern, Subject subject) {
    Owner type = ctx.names.resolve(pattern.getTypeReference(), source).owner;
    if (type == null || type.listed()) {
      return null;
    }
    return type.caseOf() == subject.enumOwner() ? type.name : null;
  }

  private Tally chain(KtIfExpression head) {
    Tally tally = new Tally(null);
    KtExpression rest = head;
    while (rest instanceof KtIfExpression current) {
      Equality found = comparisons.equality(current.getCondition());
      if (found == null || !tally.continues(found)) {
        break;
      }
      if (!tally.accept(found)) {
        return tally;
      }
      consumed.add(current);
      tally.groups.add(found.constants());
      rest = Ps.parens(current.getElse());
    }
    tally.otherwise = rest != null;
    return tally;
  }
}
