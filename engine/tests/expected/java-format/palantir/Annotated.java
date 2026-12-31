class Annotated {
    @Retryable(backoff = @Backoff, times = 2)
    @Outer(@Inner)
    int first;

    @Outer(@Inner())
    @Empty()
    int second;
}
