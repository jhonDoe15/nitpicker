package org.awaitility.core;

import java.util.concurrent.Callable;
import java.time.Duration;

public class ConditionFactory {
    public ConditionFactory atMost(Duration timeout) { return this; }
    public void until(Callable<Boolean> condition) {}
    public <T> void until(Callable<T> supplier, java.util.function.Predicate<? super T> predicate) {}
    public void untilAsserted(Runnable assertion) {}
}
