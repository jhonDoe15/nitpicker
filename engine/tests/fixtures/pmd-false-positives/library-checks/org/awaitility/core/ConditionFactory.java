package org.awaitility.core;

import java.util.concurrent.Callable;
import java.time.Duration;

public class ConditionFactory {
    public ConditionFactory atMost(Duration timeout) { return this; }
    public void until(Callable<Boolean> condition) {}
    public void untilAsserted(Runnable assertion) {}
}
