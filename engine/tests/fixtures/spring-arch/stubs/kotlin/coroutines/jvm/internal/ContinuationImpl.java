package kotlin.coroutines.jvm.internal;

public abstract class ContinuationImpl implements kotlin.coroutines.Continuation<Object> {
  protected ContinuationImpl(kotlin.coroutines.Continuation<Object> completion) {}

  protected abstract Object invokeSuspend(Object result);

  @Override
  public void resumeWith(Object result) {}
}
