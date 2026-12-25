import { describe, expect, it } from 'vitest';
import { engine } from '../test-support/engine-report.mts';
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
  'pub struct Bot;\n\nimpl Bot {\n    fn reply(&self, path: &Path) -> io::Result<()> {\n        self.send_msg(path)\n    }\n\n    fn reply_action(&self, path: &Path) -> io::Result<()> {\n        self.send_msg(path)\n    }\n\n    fn send_msg(&self, path: &Path) -> io::Result<()> {\n        fs::write(path, "hello")\n    }\n\n    fn kick(&self, path: &Path) -> io::Result<()> {\n        self.send_msg(path)\n    }\n\n';

function inBot(statement: string): string {
  return `${BOT}    pub fn run(&self, path: &Path) {\n        ${statement}\n    }\n}\n`;
}

describe.skipIf(engine === undefined)('a chat reply', () => {
  it.each([
    'self.reply(path).ok();',
    'self.reply_action(path).ok();',
    'self.send_msg(path).ok();',
    'let _ = self.reply(path);',
  ])('is a send, so it stays silent: %s', (statement) => {
    expect(droppedLines(inBot(statement))).toEqual([]);
  });

  it('is not an action that goes the same way', () => {
    expect(droppedLines(inBot('self.kick(path).ok();'))).toEqual(['self.kick(path).ok();']);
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
