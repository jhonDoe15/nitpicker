import { mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { PLUGIN_TABLE_FILE, pluginTable, pluginTableText } from './plugin-table.mts';
import { SCRIPT_TABLE_FILE, scriptTable, scriptTableText } from './script-table.mts';

mkdirSync(path.dirname(PLUGIN_TABLE_FILE), { recursive: true });
writeFileSync(PLUGIN_TABLE_FILE, pluginTableText(await pluginTable()));
writeFileSync(SCRIPT_TABLE_FILE, scriptTableText(await scriptTable()));
