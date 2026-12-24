// Writes THIRD-PARTY.md from what is really in the programs. tests/licences.sh gathers the input and calls this:
//   node scripts/licences.mjs <folder with x86_64.json, aarch64.json (cargo metadata) and crates/<name>-<version>/ (their licence files)>
// Stops at a licence nobody has allowed here.
import { existsSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';

const from = process.argv[2];
const read = (path) => readFileSync(path, 'utf8').replace(/\r\n/g, '\n').replace(/[ \t]+$/gm, '').replace(/^\n+|\s+$/g, '');
const stop = (text) => {
    console.error(text);
    process.exit(1);
};

// All of these let a program under MIT carry the code, as long as the texts below come along. The first one that fits is chosen.
const ALLOWED = ['MIT', 'MIT-0', '0BSD', 'ISC', 'BSD-3-Clause', 'BSD-2-Clause', 'Zlib', 'CC0-1.0', 'Unicode-3.0', 'CDLA-Permissive-2.0', 'Apache-2.0', 'Apache-2.0 WITH LLVM-exception'];

/** "(A OR B) AND C" becomes what we choose: [A, C]. */
const choose = (name, text) => {
    const words = (text ?? '').replace(/\//g, ' OR ').replace(/ WITH /g, '_WITH_').match(/\(|\)|[^\s()]+/g) ?? [];
    const one = () => {
        const word = words.shift();
        if (word !== '(') return word === undefined ? null : ALLOWED.includes(word.replaceAll('_WITH_', ' WITH ')) ? [word.replaceAll('_WITH_', ' WITH ')] : null;
        const inside = any();
        words.shift();
        return inside;
    };
    const all = () => {
        let found = one();
        while (words[0] === 'AND') {
            words.shift();
            const next = one();
            found = found && next && [...found, ...next];
        }
        return found;
    };
    const any = () => {
        const found = [all()];
        while (words[0] === 'OR') {
            words.shift();
            found.push(all());
        }
        const rank = (list) => Math.max(...list.map((licence) => ALLOWED.indexOf(licence)));
        return found.filter(Boolean).sort((a, b) => rank(a) - rank(b))[0] ?? null;
    };
    return any() ?? stop(`${name}: the licence "${text}" is not allowed here.`);
};

/** What ends up in the program: no build scripts, no macros, no tools for tests. */
const crates = new Map();
for (const kind of ['x86_64', 'aarch64']) {
    const about = JSON.parse(readFileSync(`${from}/${kind}.json`, 'utf8'));
    const packages = new Map(about.packages.map((item) => [item.id, item]));
    const nodes = new Map(about.resolve.nodes.map((node) => [node.id, node]));
    const [open, seen] = [[about.resolve.root], new Set()];
    while (open.length) {
        const id = open.pop();
        if (seen.has(id)) continue;
        seen.add(id);
        const item = packages.get(id);
        if (id !== about.resolve.root) crates.set(`${item.name}-${item.version}`, item);
        for (const next of nodes.get(id).deps) {
            const macro = packages.get(next.pkg).targets.some((target) => target.kind.includes('proc-macro'));
            if (!macro && next.dep_kinds.some((dep) => dep.kind === null)) open.push(next.pkg);
        }
    }
}

const MIT = read('daemon/licences/zig.txt').split('\n').slice(4).join('\n');
const flat = (text) => text.toLowerCase().replace(/[^a-z0-9]+/g, ' ').trim();
const same = new Map(); // "Copyright" lines of people with the plain MIT text
const texts = new Map(); // every other text, and whose it is
const add = (owner, text) => {
    const at = text.search(/permission is hereby granted/i);
    if (at >= 0 && flat(text.slice(at)) === flat(MIT)) {
        const lines = text.slice(0, at).split('\n').map((line) => line.trim()).filter((line) => /copyright|\(c\)|©/i.test(line));
        if (lines.length) return same.set(owner, lines);
    }
    texts.set(text, [...(texts.get(text) ?? []), owner]);
};

const rows = [];
const silent = [];
for (const [key, item] of [...crates].sort(([a], [b]) => a.localeCompare(b, 'en'))) {
    const chosen = choose(key, item.license);
    const folder = `${from}/crates/${key}`;
    const files = existsSync(folder) ? readdirSync(folder) : [];
    const fits = (file) => {
        if (/notice/i.test(file)) return true;
        const kind = [/apache/i, /mit/i, /unlicense/i, /bsd/i, /isc/i, /zlib/i, /cc0/i, /0bsd/i].filter((name) => name.test(file));
        // A file without a kind in its name, or the one that was chosen.
        return kind.length === 0 || chosen.some((licence) => kind.some((name) => name.test(licence)));
    };
    const wanted = files.filter(fits);
    for (const file of wanted) add(key, read(`${folder}/${file}`));
    if (!wanted.some((file) => !/notice/i.test(file))) silent.push({ key, chosen, item });
    rows.push(`| ${item.name} | ${item.version} | ${item.license.replace(/\//g, ' OR ')} | ${chosen.join(', ')} | ${item.repository ? `<${item.repository}>` : ''} |`);
}
for (const file of readdirSync('daemon/licences/std')) add(`${file.replace(/\.txt$/, '')} (in Rust's library)`, read(`daemon/licences/std/${file}`));
add('Rust\'s standard library', read('daemon/licences/rust.txt'));
add('musl', read('daemon/licences/musl.txt'));
add('Zig\'s runtime (arm64 only)', read('daemon/licences/zig.txt'));
for (const name of ['lucide-react', 'tailwindcss']) add(`${name} (the page in the browser)`, read(`../node_modules/${name}/LICENSE`));

const version = (name) => JSON.parse(readFileSync(`../node_modules/${name}/package.json`, 'utf8')).version;
const script = readFileSync('resources/install.sh', 'utf8');
const pick = (pattern) => script.match(pattern)?.[1] ?? stop(`install.sh no longer holds ${pattern}`);
const sums = (name) => [...script.matchAll(new RegExp(`${name}_sum=([0-9a-f]+)`, 'g'))].map((found) => found[1]);
const [restic, caddy] = [pick(/restic_(\d+\.\d+\.\d+)_linux/), pick(/caddy_(\d+\.\d+\.\d+)_linux/)];
const [resticSums, caddySums] = [sums('restic'), sums('caddy')];
if (resticSums.length !== 2 || caddySums.length !== 2) stop('install.sh has other sums than before.');
const box = (text) => `\`\`\`\`text\n${text}\n\`\`\`\``;

writeFileSync('THIRD-PARTY.md', `# Work of others

Byteprint Node is under the MIT licence (see LICENSE). This file names what it carries or uses from others. \`tests/licences.sh\` writes it; do not change it by hand.
The program holds the same text: \`byteprint-node licences\`.

## Programs beside it

They are not part of this extension. The installer fetches the first two from their makers only when the owner ticks them, and does not install a file with another sum.

| program | licence | from | checked by |
|---|---|---|---|
| restic ${restic} | BSD-2-Clause | <https://github.com/restic/restic/releases/tag/v${restic}> | SHA-256 x86_64 \`${resticSums[0]}\`, arm64 \`${resticSums[1]}\` |
| Caddy ${caddy} | Apache-2.0 | <https://github.com/caddyserver/caddy/releases/tag/v${caddy}> | SHA-512 x86_64 \`${caddySums[0]}\`, arm64 \`${caddySums[1]}\` |
| ClamAV | GPL-2.0 | not fetched and not shipped | nothing to check: if the owner has installed it, the program talks to it over its socket |
| git | GPL-2.0 | not fetched by the installer and not shipped | nothing to check: if it is on the machine, the program starts it as a program of its own |

\`daemon/Dockerfile\` is a recipe: whoever builds the image takes restic from \`restic/restic:${restic}\`, and git from Alpine. Whoever passes such an image on passes these programs on, too, with the
duties of their licences.

## In the browser

| part | version | licence |
|---|---|---|
| lucide-react | ${version('lucide-react')} | ISC, and MIT for the icons from Feather |
| tailwindcss | ${version('tailwindcss')} | MIT |

## In the program

Built with Rust 1.89. Its standard library (MIT OR Apache-2.0) and the crates in it, LLVM's libunwind and start files (Apache-2.0 WITH LLVM-exception, which asks for nothing in a finished program)
and musl (MIT) are linked in; in the arm64 one also the runtime of Zig 0.14.1 (MIT).

${rows.length} crates. Where a crate offers a choice, the fourth column is what we take. None of them asks a program that uses it to be under its own licence.

| crate | version | licence | taken | from |
|---|---|---|---|---|
${rows.join('\n')}

## Texts

### MIT

For all of these, each with its own line of copyright:

${[...same].map(([owner, lines]) => `- ${owner}: ${lines.join('; ').replace(/[<>*_]/g, (sign) => `\\${sign}`)}`).join('\n')}

${box(MIT)}
${silent.length ? `
### Without a text of their own

The packages of these crates hold no file with the licence they name. The text of MIT is above, that of Apache-2.0 below; the authors are as the package says.

${silent.map(({ key, chosen, item }) => `- ${key}: ${chosen.join(', ')}, ${item.authors.map((author) => author.trim()).join(', ').replace(/[<>*_]/g, (sign) => `\\${sign}`) || `the authors of <${item.repository}>`}`).join('\n')}

${box(read('daemon/licences/apache.txt'))}
` : ''}
${[...texts].map(([text, owners]) => `### ${owners.join(', ')}\n\n${box(text)}`).join('\n\n')}
`);
const others = silent.filter(({ chosen }) => chosen.some((licence) => !['MIT', 'Apache-2.0'].includes(licence)));
if (others.length) stop(`No text for ${others.map(({ key, chosen }) => `${key} (${chosen})`).join(', ')}`);
console.log(`${rows.length} crates, ${same.size} with the plain MIT text, ${texts.size} other texts, ${silent.length} without a text`);
