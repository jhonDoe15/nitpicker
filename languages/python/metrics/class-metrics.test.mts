import { spawnSync } from 'node:child_process';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { pythonStructureOnEngine } from '../adapters/engine/python-engine.mts';
import { pythonClassLimitFindings } from '../adapters/size/python-size.mts';
import { classesReportOf } from '../adapters/size/typed/classes-report-reader.mts';
import { textOf } from '../../../shared/values/readers.mts';
import { createMetrics, pythonUsable, script } from './python-helpers.mts';
import {
  listProductionModules,
  pythonFileLimitFindings,
  writeSourceListing,
} from './typed/metric-views.mts';

const { directory, cleanup } = createMetrics();

afterEach(cleanup);

function lines(count: number, line: (index: number) => string): string {
  return Array.from({ length: count }, (_, index) => line(index)).join('');
}

function classFindings(files: Record<string, string>, sourceRoots = ['.']) {
  const root = directory();
  for (const [file, text] of Object.entries(files)) {
    mkdirSync(path.dirname(path.join(root, file)), { recursive: true });
    writeFileSync(path.join(root, file), text);
  }
  const reportRoot = directory();
  const project = { sourceRoots };
  const { listing } = writeSourceListing({ projectRoot: root, reportRoot, project });
  const structureOut = path.join(reportRoot, 's.json');
  const classesOut = path.join(reportRoot, 'c.json');
  if (
    !pythonStructureOnEngine({
      projectRoot: root,
      listing,
      structureOut,
      classesOut,
    })
  ) {
    const result = spawnSync('python3', [script, structureOut, root, listing, classesOut], {
      encoding: 'utf8',
    });
    expect(result.stderr).toBe('');
  }
  const report = classesReportOf(readFileSync(classesOut, 'utf8'));
  const modules = listProductionModules(root, sourceRoots);
  return {
    root,
    messages: pythonClassLimitFindings(report, modules, { thresholds: {} }).map(
      ({ path: file, message }) => `${file}: ${textOf(message).split(' (')[0] ?? ''}`,
    ),
  };
}

const ATTRIBUTES = lines(11, (index) => `    attr_${String(index)}: int\n`);

describe.skipIf(!pythonUsable())('the class limits of the structure metrics script', () => {
  it('counts no fields on a Protocol or an abstract interface, as Java skips interfaces', () => {
    const { messages } = classFindings({
      'app/__init__.py': '',
      'app/ports.py': `from abc import ABC, abstractmethod\nfrom typing import Protocol\n\n\nclass Settings(Protocol):\n${ATTRIBUTES}\n\nclass Port(ABC):\n${ATTRIBUTES}\n    @abstractmethod\n    def read(self): ...\n\n\nclass Base(ABC):\n${ATTRIBUTES}\n    def read(self):\n        return 1\n`,
    });

    expect(messages).toEqual(['app/ports.py: Class Base has 11 fields']);
  });
  it('words data classes, TypedDicts and NamedTuples as records', () => {
    const { messages } = classFindings({
      'app/__init__.py': '',
      'app/models.py': `from dataclasses import dataclass\nfrom typing import NamedTuple, TypedDict\n\n\n@dataclass(frozen=True)\nclass Order:\n${ATTRIBUTES}\n\nclass Payload(TypedDict):\n${ATTRIBUTES}\n\nclass Point(NamedTuple):\n${ATTRIBUTES}`,
    });

    expect(messages).toEqual([
      'app/models.py: Record Order has 11 components',
      'app/models.py: Record Payload has 11 components',
      'app/models.py: Record Point has 11 components',
    ]);
  });
  it('counts no overload stub as a method and a nested class field only on the nested class', () => {
    const overloads = lines(
      7,
      (index) =>
        `    @overload\n    def get${String(index)}(self, k: int) -> int: ...\n    @overload\n    def get${String(index)}(self, k: str) -> str: ...\n    def get${String(index)}(self, k):\n        return k\n`,
    );
    const assignments = lines(11, (index) => `                self.f${String(index)} = 1\n`);
    const { messages } = classFindings({
      'app/__init__.py': '',
      'app/repo.py': `from typing import overload\n\n\nclass Repo:\n${overloads}`,
      'app/factory.py': `class Factory:\n    def build(self):\n        class Product:\n            def __init__(self):\n${assignments}        return Product\n`,
    });

    expect(messages).toEqual(['app/factory.py: Class Factory.build.Product has 11 fields']);
  });
  it('counts project base classes only, not an external base or a Protocol extending another', () => {
    const { messages } = classFindings({
      'app/__init__.py': '',
      'app/errors.py':
        'class AppError(Exception):\n    pass\n\n\nclass DomainError(AppError):\n    pass\n\n\nclass NotFoundError(DomainError):\n    pass\n\n\nclass UserNotFoundError(NotFoundError):\n    pass\n',
      'app/ports.py':
        'from typing import Protocol\n\n\nclass Readable(Protocol):\n    def read(self) -> bytes: ...\n\n\nclass ReadWrite(Readable, Protocol):\n    def write(self) -> None: ...\n\n\nclass Store(ReadWrite, Protocol):\n    def delete(self) -> None: ...\n\n\nclass Cache(Store, Protocol):\n    def expire(self) -> None: ...\n',
      'app/cache.py':
        'from app.ports import Cache\n\n\nclass MemoryCache(Cache):\n    def read(self) -> bytes:\n        return b""\n',
    });

    expect(messages).toEqual([]);
  });
  it('leaves generated stubs and Django tests.py out of the size limits', () => {
    const rpcs = lines(
      11,
      (index) => `        self.Call${String(index)} = channel.unary_unary("/x")\n`,
    );
    const methods = lines(21, (index) => `    def test_${String(index)}(self):\n        pass\n`);
    const files = {
      'app/__init__.py': '',
      'app/proto/__init__.py': '',
      'app/proto/orders_pb2_grpc.py': `import grpc\n\n\nclass OrdersStub(object):\n    def __init__(self, channel):\n${rpcs}`,
      'app/generated/marked.py': `# Generated by a code generator. DO NOT EDIT!\n\n\nclass Marked:\n    def __init__(self, channel):\n${rpcs}`,
      'manage.py': '',
      'polls/__init__.py': '',
      'polls/tests.py': `from django.test import TestCase\n\n\nclass QuestionTests(TestCase):\n${methods}`,
      'polls/forms.py': 'X = 1\n',
      'polls/models.py': 'X = 1\n',
      'polls/views.py': 'X = 1\n',
      'polls/urls.py': 'X = 1\n',
      'polls/admin.py': 'X = 1\n',
      'polls/apps.py': 'X = 1\n',
    };
    const { root, messages } = classFindings(files);

    expect(messages).toEqual([]);
    expect(
      pythonFileLimitFindings(root, { fileLimits: {} }).map(({ rule, path: file }) => [rule, file]),
    ).toEqual([]);
  });
  it('leaves out the models a known generator wrote, wherever its header names it', () => {
    const fields = lines(12, (index) => `    field_${String(index)}: int\n`);
    const openapi = [
      '# coding: utf-8\n\n"""\n    Petstore API\n\n    A sample API.\n\n',
      '    The version of the OpenAPI document: 1.0.0\n',
      '    Generated by OpenAPI Generator (https://openapi-generator.tech)\n\n',
      '    Do not edit the class manually.\n"""  # noqa: E501\n\n',
    ].join('');
    const model = `from pydantic import BaseModel\n\n\nclass Model(BaseModel):\n${fields}`;
    const { messages } = classFindings({
      'client/__init__.py': '',
      'client/models/pet.py': `${openapi}${model}`,
      'client/models/schema.py': `# generated by datamodel-codegen:\n#   filename:  schema.json\n\n${model}`,
    });

    expect(messages).toEqual([]);
  });
  it('keeps a hand-written module whose docstring or comment only mentions generated code', () => {
    const fields = lines(12, (index) => `    field_${String(index)}: int\n`);
    const files = {
      'app/__init__.py': '',
      'app/invoices.py': `"""Builds the auto-generated invoice numbers."""\n\n\nclass Invoice:\n${fields}${'\n'.repeat(470)}`,
      'app/ledger.py': `# DO NOT EDIT\n\n\nclass Ledger:\n${fields}`,
      'app/migrations_note.py': `# Generated by Django 5.1 on 2026-01-01\n\n\nclass Note:\n${fields}`,
    };
    const { root, messages } = classFindings(files);

    expect(messages).toEqual([
      'app/invoices.py: Class Invoice has 12 fields',
      'app/ledger.py: Class Ledger has 12 fields',
      'app/migrations_note.py: Class Note has 12 fields',
    ]);
    expect(
      pythonFileLimitFindings(root, { fileLimits: {} }).map(({ rule, path: file }) => [rule, file]),
    ).toEqual([['file-lines-limit', 'app/invoices.py']]);
  });
});
