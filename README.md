# nitpicker

**One clear way to write each thing, checked on every change.**

nitpicker is a command-line tool. You run it on your own computer after you change some code, and it lists
the mistakes it found and how to fix each one. Many are the kind that look right when you read the code.

It is not an AI. It compares your code with a fixed set of rules.

## An example

A shop sends a thank-you message for every order. For each one, the program first looks up the customer in the
database:

```ts
for (const order of orders) {
  const customer = await database.findCustomer(order.customerId);
  sendThankYou(customer);
}
```

It works. But it is like driving to the supermarket once for every item on your shopping list. With 10 orders,
nobody notices. With 1,000 orders, the program goes to the database 1,000 times, and everyone waits.

nitpicker points at the slow line and tells you:

```text
This runs `database.findCustomer()` once per item of a loop
```

It also tells you what to do instead: ask for all the customers together, before the messages go out. That turns
1,000 trips into one.

## Why it exists

AI assistants write code faster than anyone can read it. Most of it works. But it also brings small mistakes,
copies of code you already had, and yet another way of doing the same thing. People call that slop.

nitpicker is built to keep it out, with three ideas.

**One way to do each thing.** Take a function that can fail. One stops with an error. Another quietly returns
an empty list, as if there was nothing to find. When both happen in one project, you have to open every
function to know which it is. nitpicker doesn't let a failure pass quietly, so you rarely have to wonder.

**Rules, not taste.** "I would have written it differently" helps nobody. A rule here has to prevent a real
problem, and it is the same for everyone, people and AI alike. Where two ways are equally good, such as how far
to indent, nitpicker follows what your project already does.

**Checked, not promised.** You can ask an assistant to follow your rules, and it can still forget. nitpicker
checks every change the same way. It also runs your tests, and tells you when changed code has none.

## Try it

You need [Node.js](https://nodejs.org) 22.19 or newer, and a JavaScript or TypeScript project that uses Git.
For Java, Rust, Python and others, follow [these steps](docs/usage.md#without-a-packagejson) instead.

**1. Install it.** nitpicker is not on npm yet, so this downloads it from GitHub:

```sh
npm install --save-dev typescript @types/node https://github.com/jhonDoe15/nitpicker/releases/download/v0.1.0-rc.6/nitpicker-0.1.0-rc.6.tgz
```

**2. Set it up.** This writes a small settings file, `nitpicker.config.json`, and tells you if anything else
needs installing, such as a test tool:

```sh
npx nitpicker init
```

**3. Change some code, then check it:**

```sh
npx nitpicker
```

It looks only at what you changed: edits you haven't committed yet and, on a branch, everything since it left
your main branch. Older problems don't count, so there is nothing to clean up first.

A full run also runs your tests, so it can take a while. `npx nitpicker --quick` leaves them out.

If your project is only on your own computer, commit once and use `npx nitpicker --base HEAD`.

It writes its results to a `reports` folder. Your code stays as it is, unless you ask for the
simple fixes with `npx nitpicker --fix`.

nitpicker is still before version 1.0, so the rules can change from one version to the next.

## What it looks for

- **Code that gets slow as you grow**, like the thousand trips above.
- **Code that does something other than it seems to**, such as a discount of 0% that is treated as if no discount
  was set.
- **Code that is hard to change**, such as the same thing written twice.
- **Tests that prove nothing**, because they pass even when the code is broken.

See [more real examples](docs/examples.md#what-it-catches).

## When you disagree with it

Sometimes your code is right and the rule doesn't fit. Then you can
[allow it and write down why](docs/usage.md#exceptions-for-rules-nitpicker-adds), so the next reader knows.

And if nitpicker complains about code that is simply correct, that is our bug:
[please tell us](https://github.com/jhonDoe15/nitpicker/issues).

## Where to go next

- **Your language:** [TypeScript and React](docs/typescript-strict-preset.md),
  [JavaScript](docs/usage.md#javascript-preset), [Java and Spring](docs/java-preset.md),
  [Rust](docs/rust-preset.md), [Python](docs/python-preset.md), [Kotlin](docs/kotlin-preset.md) or
  [Go](docs/go-preset.md). TypeScript, Java and Rust get new rules first; Python, Kotlin and Go are on hold and
  keep working.
- **Your AI assistant:** [teach it the rules](docs/usage.md#teach-your-agent), so there is less to fix
  afterwards
- **Your team:** [check every pull request](docs/ci.md) automatically
- **When something goes wrong:** [troubleshooting](docs/troubleshooting.md)
- **Your own rules:** [write one](docs/custom-rules.md), often as a short text file
- **Everything else:** [all commands and settings](docs/usage.md),
  [every rule explained](https://github.com/jhonDoe15/nitpicker/blob/latest/docs/rules/README.md),
  [supported versions](docs/compatibility.md), [how we choose the rules](docs/mindset.md) and [what changed](CHANGELOG.md)

Want to help? [CONTRIBUTING.md](CONTRIBUTING.md) shows you where to start.

nitpicker is free to use, also at work, under the [MIT License](LICENSE).

## Where the idea comes from

nitpicker follows the thinking in Lauren Tan's talk
[All Code Is Slop (Except Mine)](https://aiengineerguide.com/til/all-code-is-slop-except-mine-by-lauren-tan/).
It describes Dune, a framework her team built for their own desktop app, with rules that leave an AI assistant
little room to go wrong. When the assistant keeps making a mistake, the team doesn't write another reminder.
They add a check that catches it.

nitpicker brings the same idea to ordinary projects, in several languages. It has no connection to that team,
and contains no code from Dune.
