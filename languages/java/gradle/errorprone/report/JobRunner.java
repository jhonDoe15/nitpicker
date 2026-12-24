package nitpicker.errorprone;

import java.io.IOException;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.List;
import java.util.Optional;
import java.util.concurrent.Callable;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.Future;
import java.util.concurrent.TimeUnit;
import java.util.stream.IntStream;
import nitpicker.errorprone.compile.JobCompiler;
import nitpicker.errorprone.compile.Outcome;
import nitpicker.errorprone.jobs.Job;

record JobRunner(Settings settings) {
  Optional<Outcome> outcome(List<Job> jobs) throws IOException {
    List<Integer> order = largestFirst(jobs);
    List<Callable<Outcome>> compiles =
        order.stream().map(jobs::get).map(JobRunner::compiling).toList();
    int threads = Math.max(1, Math.min(settings.workers(), jobs.size()));
    ExecutorService pool = Executors.newFixedThreadPool(threads);
    try {
      long left = Math.max(0, settings.deadline() - System.currentTimeMillis());
      List<Future<Outcome>> compiled = pool.invokeAll(compiles, left, TimeUnit.MILLISECONDS);
      return finished(
          IntStream.range(0, jobs.size())
              .mapToObj(number -> compiled.get(order.indexOf(number)))
              .toList());
    } catch (InterruptedException interrupted) {
      Thread.currentThread().interrupt();
      throw new IOException(interrupted);
    } finally {
      pool.shutdownNow();
    }
  }

  private static List<Integer> largestFirst(List<Job> jobs) {
    return IntStream.range(0, jobs.size())
        .boxed()
        .sorted(Comparator.comparingLong((Integer number) -> jobs.get(number).size()).reversed())
        .toList();
  }

  private static Callable<Outcome> compiling(Job job) {
    return () -> JobCompiler.outcome(job);
  }

  private static Optional<Outcome> finished(List<Future<Outcome>> inJobOrder) throws IOException {
    List<Outcome> outcomes = new ArrayList<>();
    for (Future<Outcome> outcome : inJobOrder) {
      if (outcome.isCancelled()) {
        return Optional.empty();
      }
      if (outcome.state() == Future.State.FAILED) {
        throw new IOException(outcome.exceptionNow());
      }
      outcomes.add(outcome.resultNow());
    }
    return Optional.of(Outcome.joined(outcomes));
  }
}
