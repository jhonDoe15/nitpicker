import { describe, expect, it } from 'vitest';
import { engine, engineRuleFindings } from '../test-support/engine-report.mts';
import { droppedLines } from './test-support/dropped-errors.mts';

const SAVE = 'fn save() -> io::Result<()> {\n    Ok(())\n}\n\n';
const EVENTS =
  'use std::sync::mpsc::{Sender, SyncSender};\n\n#[derive(Debug)]\npub struct Closed;\n\n';

function inRun(body: string, before = SAVE): string {
  return `${before}pub fn run(path: &Path) {\n    ${body}\n}\n`;
}

describe.skipIf(engine === undefined)('a dropped error that is not one', () => {
  it.each([
    'Err(_) => {\n            eprintln!("lost");\n            return;\n        }',
    'Err(error) => eprintln!("{error}"),',
  ])('is not the wildcard after an arm that takes every error: %s', (arm) => {
    const body = `match load(path) {\n        Ok(Some(_)) => {}\n        ${arm}\n        _ => {}\n    }`;
    const load = 'fn load(path: &Path) -> io::Result<Option<u8>> {\n    Ok(None)\n}\n\n';

    expect(droppedLines(inRun(body, load))).toEqual([]);
  });

  it('is still the wildcard after an arm that takes only some errors', () => {
    const body =
      'match save() {\n        Ok(()) => {}\n        Err(e) if e.kind() == io::ErrorKind::NotFound => println!("{e}"),\n        _ => {}\n    }';

    expect(droppedLines(inRun(body))).toEqual(['match save() {']);
  });

  it.each([
    'self.tx.send(1).map_err(|_| Closed)',
    'self.tx.send(1).map_err(|_| Closed)?;\n        Ok(())',
    'if self.tx.send(1).is_err() {\n            return Err(Closed);\n        }\n        Ok(())',
    'self.bounded.try_send(1).map_err(|_| Closed)',
  ])('is not a function that only sends: %s', (body) => {
    const code = `${EVENTS}pub struct Bus {\n    tx: Sender<u8>,\n    bounded: SyncSender<u8>,\n}\n\nimpl Bus {\n    fn emit(&self) -> Result<(), Closed> {\n        ${body}\n    }\n\n    pub fn run(&self) {\n        let _ = self.emit();\n    }\n}\n`;

    expect(droppedLines(code)).toEqual([]);
  });

  it('is a function that sends and also writes', () => {
    const code = `${EVENTS}fn emit(tx: &Sender<u8>, path: &Path) -> io::Result<()> {\n    fs::write(path, "x")?;\n    tx.send(1).map_err(io::Error::other)\n}\n\npub fn run(tx: &Sender<u8>, path: &Path) {\n    emit(tx, path).ok();\n}\n`;

    expect(droppedLines(code)).toEqual(['emit(tx, path).ok();']);
  });

  it('is not a call inside a panic hook', () => {
    const body =
      'std::panic::set_hook(Box::new(|_| {\n        let _ = save();\n        save().ok();\n    }));';

    expect(droppedLines(inRun(body))).toEqual([]);
  });

  it.each([
    'if let Err(error) = save() {\n        eprintln!("{error}");\n        let _ = fs::write(path, "undo");\n    }',
    'match save() {\n        Ok(()) => {}\n        Err(error) => {\n            eprintln!("{error}");\n            save().ok();\n        }\n    }',
    'if save().is_err() {\n        eprintln!("failed");\n        save().ok();\n    }',
  ])('is not a second step after the first failure was logged: %s', (body) => {
    expect(droppedLines(inRun(body))).toEqual([]);
  });

  it.each([
    'if let Err(error) = save() {\n        save().ok();\n        eprintln!("{error}");\n    }',
    'if path.exists() {\n        eprintln!("there");\n        save().ok();\n    }',
  ])('is a call with no failure logged before it: %s', (body) => {
    expect(droppedLines(inRun(body))).toEqual(['save().ok();']);
  });
});

describe.skipIf(engine === undefined)('a dropped error that was missed', () => {
  it.each([
    'io::BufWriter::new(fs::File::create(path)?)',
    'io::BufWriter::with_capacity(64, fs::File::create(path)?)',
    'io::LineWriter::new(fs::File::create(path)?)',
  ])('is a flush of a writer around a file: %s', (writer) => {
    const code = `use std::io::Write;\n\npub fn save(path: &Path) -> io::Result<()> {\n    let mut out = ${writer};\n    out.flush().ok();\n    Ok(())\n}\n`;

    expect(droppedLines(code)).toEqual(['out.flush().ok();']);
  });

  it('is not a flush of a writer around the terminal', () => {
    const code =
      'use std::io::Write;\n\npub fn say() {\n    let mut out = io::BufWriter::new(io::stdout());\n    out.flush().ok();\n}\n';

    expect(droppedLines(code)).toEqual([]);
  });

  it.each(['Ok(())', 'Ok(_)'])('is an if let %s that does nothing', (pattern) => {
    const statement = `if let ${pattern} = save() {}`;

    expect(droppedLines(inRun(statement))).toEqual([statement]);
  });
});

const BOT =
  'pub struct Bot;\n\nimpl Bot {\n    fn reply(&self, path: &Path, room_id: u64) -> io::Result<()> {\n        self.send_msg(path, room_id)\n    }\n\n    fn reply_action(&self, path: &Path, room_id: u64) -> io::Result<()> {\n        self.send_msg(path, room_id)\n    }\n\n    fn send_msg(&self, path: &Path, room_id: u64) -> io::Result<()> {\n        fs::write(path, "hello")\n    }\n\n    fn kick(&self, path: &Path, room_id: u64) -> io::Result<()> {\n        self.send_msg(path, room_id)\n    }\n\n';

function inBot(statement: string): string {
  return `${BOT}    pub fn run(&self, path: &Path, id: u64) {\n        ${statement}\n    }\n}\n`;
}

describe.skipIf(engine === undefined)('a chat reply', () => {
  it.each([
    'self.reply(path, id).ok();',
    'self.reply_action(path, id).ok();',
    'self.send_msg(path, id).ok();',
    'let _ = self.reply(path, id);',
  ])('is a send, so it stays silent: %s', (statement) => {
    expect(droppedLines(inBot(statement))).toEqual([]);
  });

  it('is not an action that goes the same way', () => {
    expect(droppedLines(inBot('self.kick(path, id).ok();'))).toEqual(['self.kick(path, id).ok();']);
  });
});

describe.skipIf(engine === undefined)('a function that logs its failure and returns it', () => {
  const JOIN =
    'fn join(path: &Path) -> io::Result<()> {\n    match fs::write(path, "x") {\n        Ok(()) => Ok(()),\n        Err(error) => {\n            eprintln!("{error}");\n            Err(error)\n        }\n    }\n}\n\n';
  const SOME =
    'fn join(path: &Path) -> io::Result<()> {\n    fs::write(path, "a")?;\n    match fs::write(path, "x") {\n        Ok(()) => Ok(()),\n        Err(error) => {\n            eprintln!("{error}");\n            Err(error)\n        }\n    }\n}\n\n';
  const MAPPED =
    'fn join(path: &Path) -> io::Result<()> {\n    fs::write(path, "x").inspect_err(|error| eprintln!("{error}"))?;\n    Ok(())\n}\n\n';

  it.each([
    ['in the arm that returns it', JOIN],
    ['on the way up', MAPPED],
  ])('stays silent when every path logs %s', (_, before) => {
    expect(droppedLines(inRun('join(path).ok();', before))).toEqual([]);
  });

  it('is told when only some paths log', () => {
    expect(droppedLines(inRun('join(path).ok();', SOME))).toEqual(['join(path).ok();']);
  });
});

describe.skipIf(engine === undefined)('fuzz code', () => {
  const WRITE = 'pub fn run() {\n    let _ = std::fs::write("a", "b");\n}\n';
  const rules = (file: string) => engineRuleFindings({ [file]: WRITE }).map(({ rule }) => rule);

  it.each(['fuzz/fuzz_targets/parse.rs', 'src/fuzzing.rs'])('is test code: %s', (file) => {
    expect(rules(file)).toEqual([]);
  });

  it('is not every file of that kind of name', () => {
    expect(rules('src/fuzz.rs')).toEqual(['no-silent-error-drop']);
  });
});

describe.skipIf(engine === undefined)('a send', () => {
  it('may be unbounded_send, also wrapped', () => {
    const code =
      'use futures::channel::mpsc::UnboundedSender;\n\npub struct Closed;\n\nfn emit(tx: &UnboundedSender<u8>) -> Result<(), Closed> {\n    tx.unbounded_send(1).map_err(|_| Closed)\n}\n\npub fn run(tx: &UnboundedSender<u8>) {\n    emit(tx).ok();\n}\n';

    expect(droppedLines(code)).toEqual([]);
  });

  it.each([
    'std::sync::mpsc::Sender',
    'tokio::sync::oneshot::Sender',
    'tokio::sync::broadcast::Sender',
    'crossbeam_channel::Sender',
    'crossbeam::channel::Sender',
    'flume::Sender',
    'async_channel::Sender',
  ])('goes on a channel of %s', (sender) => {
    const code = `use ${sender};\n\npub struct Closed;\n\nfn emit(tx: Sender<u8>) -> Result<(), Closed> {\n    tx.send(1).map_err(|_| Closed)\n}\n\npub fn run(tx: Sender<u8>) {\n    emit(tx).ok();\n}\n`;

    expect(droppedLines(code)).toEqual([]);
  });

  it('is not what a type of the project calls a sender', () => {
    const code =
      'pub struct Failed;\n\npub struct EmailSender;\n\nimpl EmailSender {\n    fn send(&self) -> Result<(), Failed> {\n        Err(Failed)\n    }\n}\n\nfn welcome(mail: &EmailSender) -> Result<(), Failed> {\n    mail.send()\n}\n\npub fn run(mail: &EmailSender) {\n    welcome(mail).ok();\n}\n';

    expect(droppedLines(code)).toEqual(['welcome(mail).ok();']);
  });
});

describe.skipIf(engine === undefined)('a function that writes to the writer it is given', () => {
  const REPORT =
    'use std::io::Write;\n\nfn report(out: &mut impl Write) -> io::Result<()> {\n    writeln!(out, "a")?;\n    out.flush()\n}\n\nfn keep(out: &mut impl Write, path: &Path) -> io::Result<()> {\n    fs::write(path, "x")?;\n    writeln!(out, "kept")\n}\n\n';

  it.each([
    'report(&mut std::io::stdout().lock()).ok();',
    'report(&mut std::io::stderr()).ok();',
    'let mut out = io::stdout().lock();\n    report(&mut out).ok();',
  ])('prints to the terminal when it gets one: %s', (body) => {
    expect(droppedLines(inRun(body, REPORT))).toEqual([]);
  });

  it('is told when the writer is a file', () => {
    const body =
      'let Ok(mut file) = fs::File::create(path) else { return };\n    report(&mut file).ok();';

    expect(droppedLines(inRun(body, REPORT))).toEqual(['report(&mut file).ok();']);
  });

  it('is told when it does more than write', () => {
    const body = 'keep(&mut std::io::stdout(), path).ok();';

    expect(droppedLines(inRun(body, REPORT))).toEqual([body]);
  });
});

describe.skipIf(engine === undefined)('a function that sets a value once', () => {
  const ONCE =
    'use std::sync::OnceLock;\n\nstatic NAME: OnceLock<u8> = OnceLock::new();\n\npub struct Taken;\n\n';

  it.each([
    'let mut fresh = false;\n    NAME.get_or_init(|| {\n        fresh = true;\n        value\n    });\n    if fresh { Ok(()) } else { Err(Taken) }',
    'NAME.set(value).map_err(|_| Taken)',
  ])('fails only when it was set before: %s', (body) => {
    const before = `${ONCE}fn name(value: u8) -> Result<(), Taken> {\n    ${body}\n}\n\n`;

    expect(droppedLines(inRun('name(1).ok();', before))).toEqual([]);
  });
});

describe.skipIf(engine === undefined)('a function that stores its failure', () => {
  function register(list: string): string {
    return `pub struct Taken;\n\npub struct Names {\n    seen: Vec<u8>,\n    ${list}: Vec<u8>,\n}\n\nimpl Names {\n    fn add(&mut self, name: u8) -> Result<(), Taken> {\n        if self.seen.contains(&name) {\n            self.${list}.push(name);\n            return Err(Taken);\n        }\n        self.seen.push(name);\n        Ok(())\n    }\n\n    pub fn run(&mut self) {\n        self.add(1).ok();\n    }\n}\n`;
  }

  it('is silent when it keeps it in a list of failures', () => {
    expect(droppedLines(register('duplicates'))).toEqual([]);
  });

  it('is told when what it keeps is not a failure', () => {
    expect(droppedLines(register('history'))).toEqual(['self.add(1).ok();']);
  });
});

describe.skipIf(engine === undefined)('a chat name without a sign of chat', () => {
  it.each(['send_message', 'reply'])('is told: %s', (name) => {
    const code = `pub struct Wire;\n\nimpl Wire {\n    fn ${name}(&self, path: &Path) -> io::Result<()> {\n        fs::write(path, "x")\n    }\n\n    pub fn run(&self, path: &Path) {\n        self.${name}(path).ok();\n    }\n}\n`;

    expect(droppedLines(code)).toEqual([`self.${name}(path).ok();`]);
  });

  it.each(['channel: ChannelId', 'chat_id: u64', 'event: &RoomEvent'])(
    'is silent with one: %s',
    (parameter) => {
      const code = `pub struct Bot;\n\nimpl Bot {\n    fn send_message(&self, ${parameter}) -> io::Result<()> {\n        fs::write("a", "x")\n    }\n\n    pub fn run(&self) {\n        self.send_message(todo!()).ok();\n    }\n}\n`;

      expect(droppedLines(code)).toEqual([]);
    },
  );
});

describe.skipIf(engine === undefined)('a step after a log that is no failure', () => {
  it.each(['debug', 'info'])('is told after %s', (level) => {
    const body = `if let Err(error) = save() {\n        log::${level}!("{error}");\n        save().ok();\n    }`;

    expect(droppedLines(inRun(body))).toEqual(['save().ok();']);
  });
});

const SHARED =
  'use std::sync::OnceLock;\n\nstatic NAME: OnceLock<u8> = OnceLock::new();\n\npub struct Taken;\n\n';

describe.skipIf(engine === undefined)('a function that uses a shared value', () => {
  it.each([
    'fs::write(NAME.get_or_init(|| 1).to_string(), "x").map_err(|_| Taken)',
    'if *NAME.get_or_init(|| 1) == 0 {\n        Ok(())\n    } else {\n        fs::write("a", "x").map_err(|_| Taken)\n    }',
    'NAME.get_or_init(|| value);\n    if value == 0 { Err(Taken) } else { Ok(()) }',
  ])('is told when it can fail for another reason: %s', (body) => {
    const before = `${SHARED}fn name(value: u8) -> Result<(), Taken> {\n    ${body}\n}\n\n`;

    expect(droppedLines(inRun('name(1).ok();', before))).toEqual(['name(1).ok();']);
  });

  it.each([
    'let kept = NAME.get_or_init(|| value);\n    if *kept == value { Ok(()) } else { Err(Taken) }',
    'if NAME.set(value).is_err() {\n        return Err(Taken);\n    }\n    Ok(())',
  ])('is silent when it fails only for a value set before: %s', (body) => {
    const before = `${SHARED}fn name(value: u8) -> Result<(), Taken> {\n    ${body}\n}\n\n`;

    expect(droppedLines(inRun('name(1).ok();', before))).toEqual([]);
  });
});

function inSender(parameter: string, before = ''): string {
  return `${before}pub struct Queue;\n\nimpl Queue {\n    fn send_message(&self, ${parameter}) -> io::Result<()> {\n        fs::write("a", "x")\n    }\n\n    pub fn run(&self) {\n        self.send_message(todo!()).ok();\n    }\n}\n`;
}

describe.skipIf(engine === undefined)('the word channel', () => {
  it.each(['channel: &Channel', 'channel: &lapin::Channel'])(
    'does not make a chat of a broker: %s',
    (parameter) => {
      expect(droppedLines(inSender(parameter))).toEqual(['self.send_message(todo!()).ok();']);
    },
  );

  it.each(['channel_id: u64', 'channel: serenity::model::channel::GuildChannel'])(
    'does as an id or a type of a chat library: %s',
    (parameter) => {
      expect(droppedLines(inSender(parameter))).toEqual([]);
    },
  );
});

describe.skipIf(engine === undefined)('a field that only contains a word for failure', () => {
  it('does not store one', () => {
    const code =
      'pub struct Taken;\n\npub struct Cache {\n    invalidated: Vec<u8>,\n}\n\nimpl Cache {\n    fn drop_key(&mut self, key: u8) -> Result<(), Taken> {\n        if key > 1 {\n            self.invalidated.push(key);\n            return Err(Taken);\n        }\n        Ok(())\n    }\n\n    pub fn run(&mut self) {\n        self.drop_key(1).ok();\n    }\n}\n';

    expect(droppedLines(code)).toEqual(['self.drop_key(1).ok();']);
  });
});

describe.skipIf(engine === undefined)('a function of the project that only removes', () => {
  it.each([
    'fs::remove_file(path)',
    'fs::remove_dir_all(path).map_err(|error| io::Error::other(error))?;\n    Ok(())',
    'match fs::remove_file(path) {\n        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),\n        other => other,\n    }',
  ])('is silent like the removal itself: %s', (body) => {
    const before = `fn discard(path: &Path) -> io::Result<()> {\n    ${body}\n}\n\n`;

    expect(droppedLines(inRun('let _ = discard(path);', before))).toEqual([]);
  });

  it('is told when it also writes', () => {
    const before =
      'fn discard(path: &Path) -> io::Result<()> {\n    fs::write("log", "x")?;\n    fs::remove_file(path)\n}\n\n';

    expect(droppedLines(inRun('let _ = discard(path);', before))).toEqual([
      'let _ = discard(path);',
    ]);
  });
});
