package javax.el;

public abstract class ExpressionFactory {
    public abstract ValueExpression createValueExpression(ELContext context, String expression, Class<?> type);
}
