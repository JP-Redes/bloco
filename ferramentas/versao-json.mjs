// Escreve o versao.json que o app lê: até 6 linhas "- " das notas, antes do primeiro "---". Uso: NOTAS="..." node versao-json.mjs <dono/repo> <tag> <arquivo.apk> <saida>
import { writeFileSync } from 'node:fs';
const [repo, tag, apk, saida] = process.argv.slice(2);
if (!/^v\d+\.\d+\.\d+$/.test(tag)) throw new Error('A tag precisa ser vX.Y.Z');
const notas = (process.env.NOTAS || '').split(/^---\s*$/m)[0].split(/\r?\n/).filter((l) => /^\s*-\s+/.test(l)).map((l) => l.replace(/^\s*-\s+/, '').trim()).filter(Boolean).slice(0, 6);
const v = { versao: tag.slice(1), apk: `https://github.com/${repo}/releases/download/${tag}/${apk}`, notas };
writeFileSync(saida, JSON.stringify(v, null, 2) + '\n');
