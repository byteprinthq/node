# Using the program from your extension

The extension **Node** puts a small program beside Wings and gives you one PHP class, `Node\Program`, to use it. Your
extension never talks to the node by itself, and the browser never does either.

## Set up

In your `extension.json`:

```json
"requires": { "panel": "^2.0", "extensions": { "node": "^1.0" } }
```

The panel then loads Node before yours, and the class is simply there.

Two rules come first:

1. **Rights are your job.** `Program` does what it is told. Check in your route that the person may do it, both your own right
   and the panel's right for the same thing: whoever may not read files (`file.read-content`) may not search them either.
   The class adds what the egg hides (`file_denylist`) by itself.
2. **Say so when there is no program.** A node without it is normal. Ask `whyNot()` before you show a button, and show the
   sentence, not an empty page.

```php
use Node\Program;
use Node\Trouble;

$program = Program::of($server);

if ($reason = $program->whyNot('search')) {
    // missing, silent, old, switched_off, not_there or no_ports. new Trouble($reason)->getMessage() is a sentence in the person's language.
    return new JsonResponse(['ready' => false, 'message' => (new Trouble($reason))->getMessage()]);
}
```

`whyNot()` and `can()` are remembered for a minute, so you may call them for every page. `lookAgain()` forgets.
The words for them are `search`, `sizes`, `fetch`, `backup`, `proxy`, `motd` and `scan`. Parts that came later have words of their own; an older program answers `old` for them:
`sizes_hidden`, `scan_expect` and `backup_exact` (1.1.0). For the options of names look into `info()['proxy']['options']`.

## When something goes wrong

Every call may throw `Node\Trouble`:

| | |
|---|---|
| `$trouble->reason` | a short code to decide by |
| `$trouble->getMessage()` | a sentence in the language of the person, ready to show |
| `$trouble->more` | what you need to go on, such as the fingerprint of an unknown machine |
| `$trouble->detail` | English, technical, for the log or for a pattern that is wrong |

If you do not catch it, the panel answers with the sentence and a fitting status (404, 422, 429 or 503), and
`httpErrorToHuman(error)` in the browser shows it.

Codes you will meet: `missing` `silent` `old` `other_key` `switched_off` `not_there` `no_ports` `not_signed` (the node),
`busy` `too_slow` `stopped` (the work), `not_found` `path` `link` `no_access` `not_ours` `not_folder` `not_file` `exists` `no_room`
`disk_full` (files), `address` `address_unknown` `address_private` `no_connection` `certificate` (addresses),
`pattern` (search), `question` (a mistake in your call), `inside` (a mistake of the program).

## Paths

Paths start at the folder of the server: `plugins/Essentials/config.yml`. A slash in front does not matter. `..` is refused, and so
is every path that leads through a link: a server could point one anywhere. What the program writes belongs to the user
of the servers, as with Wings, and counts against the disk space of the server.

Wings makes the folder of a new server as root and hands it over at the first start. Until then the program cannot write there: `fetch`, `restore`,
`pack` and `scan` end with `not_ours` before they begin, and a single file that cannot be written has this code in `problems` (`no_access` is
what the other machine refuses). Start the server once, with the knowledge of the person.

## Answered at once

### search

```php
$hits = $program->search([
    'text' => 'motd',           // the only one you need
    'look_in' => 'both',        // names, text, both
    'pattern' => false,         // text is a regular expression (Rust's: no lookaround, always fast)
    'same_case' => false,
    'whole_words' => false,
    'folder' => 'plugins',      // only below this folder
    'only' => ['*.yml'],        // file names or paths with * ? {a,b} **
    'except' => ['logs'],
    'hits' => 500,              // 5000 at most
    'per_file' => 50,
    'seconds' => 20,            // 50 at most
]);
foreach ($hits as $hit) {
    // ['path' => 'server.properties', 'line' => 12, 'text' => 'motd=Hello', 'from' => 0, 'to' => 4]
    // ['path' => 'plugins/Motd', 'folder' => true, 'size' => 0, 'modified' => 1766430000]
}
$end = $hits->getReturn();      // ['hits' => 2, 'files' => 310, 'left_out' => 4, 'early' => null]
```

Hits arrive while the search runs, in no order. `text` is the line, or 240 characters around the hit in a long one; `from` and `to`
are characters in it. `left_out` counts files that are binary, over 32 MB or not readable. `early` is `hits` or `time`
when there may be more: tell the person. PHP gives a request 60 seconds, so leave `seconds` below 50.

### sizes

```php
$sizes = $program->sizes('world', biggest: 20, seconds: 30);
// ['folder' => 'world', 'size' => 1320, 'more' => false, 'early' => false,
//  'entries' => [['name' => 'region', 'folder' => true, 'size' => 1000, 'files' => 12, 'modified' => …], …],   biggest first
//  'biggest' => [['world/region/r.0.0.mca', 1000], …],
//  'seen' => ['files' => 13, 'folders' => 1, 'unread' => 0]]
```

What the egg hides is in no number, and a hidden folder is `not_found` (from 1.1.0; if the egg hides something and the program is older, the call ends with `old`; ask
`whyNot('sizes_hidden')`). `except: ['/.trash']` leaves out more, with lines like in a .gitignore. So `size` can be smaller than what counts against the disk space.

Counted as Wings counts: a file with two names counts once. `early` means the time was over and the numbers are too small.

### read (from 1.4.0)

```php
$piece = $program->read('logs/latest.log', -65536, 65536);   // the last 64 KB
// size: the whole file, from: where the bytes begin, modified, bytes
```

4 MB at a time, and 512 MB a minute for one server, then `busy`. An offset below zero is counted from the end, one behind the end gives no bytes. What the egg hides is `not_found`, a link
is `link`, a pipe or a device `not_file`. To download a whole file use the panel's own address for it: it comes straight from Wings.

### info

`$program->info()` gives `version`, `api`, `arch`, `can`, `off`, `sandbox`, `jobs` and `limits`. You rarely need it; `whyNot()` is made of it.

### Questions that are answered at once

From 1.2.0 a node answers a few at the same time: about files 4, about files moved away 3, about other machines 8, about backups 4, and for one server two of each kind. More of them wait up to
eight seconds, then it is `busy`: say so and let the person try again. Each ends after 60 seconds, or when your request ends. A list that would be too long ends early, and `more` is then true or says how many
are missing.

## Long work: jobs

What takes long returns the id of a job at once. One job of a kind runs per server (all about backups are one
kind); another is refused with `busy`.
A node does two at the same time, the others wait: `status` is `waiting` then. Fetches and all other jobs do not wait for each other, a job that takes over ten minutes makes room
for another, and servers take turns.

```php
$job = $program->fetch($source, $options);      // 32 letters and digits. Keep it, if you want to find it again.

$progress = $program->follow($job, 'your-id', $request->user(), 'ext.your-id.use', YourEnd::class, ['import' => $import->id]);
return new JsonResponse(['progress' => $progress]);
```

`follow()` turns the job into progress of the panel. In the browser:

```tsx
const { data } = useExtensionJobProgress(progress, { serverUuid });      // status, percent, message
```

It looks every few seconds from the queue, for a moment only, so it does not block the queue. The panel's queue worker has to
run. When the job has ended, **however it ended**, `YourEnd` is called once in the queue:

```php
final class YourEnd implements \Node\WhenDone
{
    public function jobEnded(Server $server, array $state, array $with): void
    {
        // $state['status']: done, failed, stopped, interrupted or lost
        // $state['result'] when done, $state['problem'] when failed: \Node\Trouble::from($state['problem'])->getMessage()
        // Write into the activity log of the server here or when you start it.
    }
}
```

`$with` is stored in the queue. Put ids into it, never passwords.

By hand: `job($id)` gives the state, `jobs()` those of the server (seven days, the last 50; from 1.2.0 one with a result over 8 KB comes without it and with `big: true`: ask `job($id)` for that one), `stop($id)` asks it to end. A state is

```php
['id' => '…', 'kind' => 'fetch', 'server' => '…', 'status' => 'running', 'step' => 'files', 'done' => 1048576, 'total' => 5242880,
 'files' => 31, 'now' => 'world/region/r.0.0.mca', 'started' => 1766430000, 'ended' => null, 'result' => null, 'problem' => null]
```

`total` is null while nobody knows it. `status` is `waiting`, `running`, `done`, `failed`, `stopped` or `interrupted` (the program or the machine
was restarted). A job id only works for the server it belongs to.

A failed start is an exception at once: `busy`, `updating` (the program is about to be replaced: try again in a moment; after its last job it is away for some seconds, so `silent` while you follow a job means ask again, the result is kept), a wrong path, a wrong address. Everything later is in the state.

### Fetching files

A source is one of these. Do not store passwords unless the person asked for it, and then encrypted.

```php
$source = ['kind' => 'sftp', 'host' => 'old.example.com', 'port' => 22, 'user' => 'me', 'password' => '…',
           // or 'key' => '-----BEGIN…', 'passphrase' => '…'
           'host_key' => 'SHA256:…'];
$source = ['kind' => 'ftp', 'host' => '…', 'port' => 21, 'user' => '…', 'password' => '…',
           'tls' => 'explicit',            // explicit, implicit, or none: then everybody on the way can read the password. Say so.
           'certificate' => null];
$source = ['kind' => 'archive', 'address' => 'https://…/pack.zip'];               // zip, tar, tar.gz
$source = ['kind' => 'git', 'address' => 'https://…/repo.git', 'branch' => null, 'user' => null, 'password' => null];
```

**Keys.** Read are private keys in the format of OpenSSH, with a passphrase or without, and `RSA PRIVATE KEY`, `EC PRIVATE KEY` and `PRIVATE KEY` without one. A key that asks for more than 1000 rounds
of work, or is in another format, is refused with `key`; its detail says how to save it again. From 1.2.1 a key of PuTTY is refused with `putty_key`, and the sentence says how to convert it.

**Unknown machines.** Without `host_key` an SFTP machine is refused with `host_unknown`, and `$trouble->more['host_key']` holds its fingerprint.
Show it, let the person confirm it, and ask again with it. Another key later is `host_changed`: do not offer to go on with one click. FTP with a
certificate nobody vouches for works the same: `certificate_unknown`, `more['certificate']`.

`$program->look($source, $folder)` answers in a few seconds:

| | |
|---|---|
| `sftp`, `ftp` | `items` with `name`, `kind` (`folder`, `file`, `other`), `size`, `modified`, and `more` when there are over 5000 |
| `archive` | `format`, `size` (null if unknown) |
| `git` | `main`, `branches`, `tags` |

`$program->fetch($source, $options)` returns a job:

| option | |
|---|---|
| `folder` | the folder there whose contents are brought (`sftp`, `ftp`) |
| `names` | only these names in it. Leave out for all |
| `to` | the folder of the server they go into |
| `replace` | `always`; `never`: files that are there stay; `newer`: they stay unless the other one was changed later (if its time is not known, they stay) |
| `unwrap` | when everything lies in one folder, leave that folder out |
| `compare` | `true`: write nothing, only say what differs (`sftp`, `ftp`), see below |

Steps are `measuring`, `listing`, `download`, `unpacking`, `files`. The result: `files`, `bytes`, `same` (there already, unchanged), `kept` (not replaced),
`left_out` (links, devices, hidden files), `failed` and `problems`, a list of `[path, code]` with 100 at most. A job with `failed` above zero is still `done`: tell the person.

If the files that are missing cannot fit (`sftp`, `ftp`, `git`), the job ends with `no_room` or `disk_full` before it writes anything.

**Comparing.** With `compare` the steps are `listing` and `comparing`, and the result is `files` and `bytes` (everything there), `same`, `missing`, `missing_bytes`,
`different`, and of these `newer_here`, `newer_there` (`replace` with `newer` brings these) and `other_size`, then `time_unknown` (as big as here, but the other machine tells no time), `left_out`, and `differ`, a list of 100 at
most: `[path, "missing" | "size" | "time" | "kind"]`. `kind` means that a folder or a link is in its place. Contents are not compared.

**Going on.** A broken connection is tried again by itself. After a stop, a restart or a failure, start the same fetch again: files with the same size and time are
skipped and a half file is continued (SFTP and FTP; old FTP servers do not tell the time of a file, then all are fetched again). Codes: `sign_in` `key` `putty_key` `no_sftp` `too_big` `too_many` `no_archive` `bomb` `broken` `branch` `no_git`.

### Backups

A place is where backups lie and the password they are encrypted with. Make a long random one, keep it with `->secret()`, and tell the owner to keep a copy:
without it the backups are lost.

```php
$place = ['password' => $long, 'store' => ['kind' => 'local', 'name' => 'main']];                       // a-z, 0-9 and -
$place = ['password' => $long, 'store' => ['kind' => 's3', 'address' => 'https://s3.example.com/bucket/folder', 'region' => '', 'key' => '…', 'secret' => '…',
                                           'in_path' => true]];                                         // most services other than Amazon
$place = ['password' => $long, 'store' => ['kind' => 'sftp', 'folder' => '/srv/backups',
                                           'login' => ['host' => '…', 'port' => 22, 'user' => '…', 'key' => '…', 'host_key' => 'SHA256:…']]];
```

Servers may share a place: equal files are stored once. Every call only sees the backups of its own server, unless you name another one with `$from` (its uuid).
**Then you have to check that the person may see that server's files, too.** `backups`, `backupFiles`, `compareBackups`, `forget` and `check` also work when the
server is no longer on the node.

| call | |
|---|---|
| `backups($place, $from)` | list of `id`, `time`, `tags`, `files`, `size`, `added` (new bytes stored), newest first |
| `backupFiles($place, $id, $folder, $from, $seconds)` | `items` like above, and `more` |
| `backup($place, $ignored, $tags)` | job. Result: `id`, `files`, `size`, `added`, `new`, `changed`, `space`, and what is **not** in it, see below |
| `restore($place, $id, $paths, $exact, $options)` | job. Everything, or only `$paths`. Options: `to` (a folder everything goes into instead), `overwrite` (`always`, `newer`, `never`), `from`, `verify` (reads every file again and compares), `guard` (see below). Result: `files`, `size`, `same`, `deleted` |
| `pack($place, $id, $path, $to, $from)` | job. A file as it is, or a folder as a zip file, as the new file `$to` in the server, for a download. Paths in the zip file begin at the folder of the server. Result: `file`, `size`, `kind` (`file` or `zip`) |
| `compareBackups($place, $old, $new, $from, $seconds)` | `changes`, a list of `[path, "added" \| "removed" \| "changed"]` with 2000 at most, the counts `added`, `removed`, `changed`, and `more` |
| `forget($place, $which)` | job. `['ids' => [...]]` or `['keep' => ['last' => 3, 'hourly' => 0, 'daily' => 7, 'weekly' => 4, 'monthly' => 6, 'yearly' => 0]]`. Result: `gone`, `left`, `space` |
| `tag($place, $ids, $add, $remove)` | job. Tags of backups that are there already. restic writes each of them anew. Result: `ids`, the new id for each old one |
| `isReady()` | can files be written? Not before the server was started once |
| `check($place, $read)` | job. Looks whether everything is whole and reads `$read` percent of the data again |
| `Program::on($node)->testPlace($place)` | throws what is wrong; makes the place if nothing is there, and says whether it did |
| `Program::on($node)->tryPlace($place)` | from 1.2.1: both of these calls as a job, for a slow storage: single steps may take five minutes. `Program::on($node)->job($id)` tells how it goes; the result has `made` and `servers`. One at a time per node, else `busy`. With an older program it throws `old`: ask `testPlace` then, which ends after 55 seconds |
| `Program::on($node)->backupServers($place)` | every server with backups there, also those that are gone: `server` (uuid), `backups` (how many), `time` and `tags` of the newest |

**What is not in a backup.** The job is `done` also when files could not be read. So look at `complete`: `false` means there are holes, null an older program that only knew `unread`. All of this names 5000 paths at most, the counts are exact:

- `unread`, `unread_count`: could not be read
- `left_out`, `left_out_count`: `[path, "ignored" | "part"]`, by your lines, or a half file of this program itself. A folder counts once, with everything in it
- `kept_in`: should have been left out, but is saved (only with very many line breaks in names)

Everything else in the server is in the backup.

**Nothing lost for good.** With `guard` a restore first compares the files of the server, the backup to bring back, and a backup of how the server is now, which you made just before:
`'guard' => ['place' => $place, 'id' => $now, 'own' => ['.my-folder']]`. If a file would be deleted or overwritten that the backup of now does not hold with the same size and time, nothing is changed and the job fails with
`not_held`. Its problem has `more`: `files` (500 at most), `count`, `hidden` (so many of them the egg hides, never named), `unseen` (could not be looked at) and `sum`. Show that. If the person wants it all the same, ask again with
`'let_go' => $sum`; if the list is another one by then, it stops again. `own` are folders of your extension that nobody misses. Keep the server stopped in between.

**Hidden files.** `restore` of everything brings back all of it, also what the egg hides, as Wings does. A hidden path in `$paths` is refused (`hidden`), and so is a backup with hidden files that
goes into another folder (`to`) or comes from another server (`from`).

Stop the server before `restore`; the program does not do that for you. A backup of a running server is as good as one of Wings: files that change meanwhile may not
fit together. Local places count against the disk of the machine, not of the server, so offer rules for `forget`.
`space` is what the backups of this server need at the place in bytes, equal data counted once (null if counting takes too long). `pack` and `restore` with `to` refuse
with `hidden` when there is a file inside that the egg hides, because it could be read in its new place. There is no copying from one place to another: save twice instead.
`$seconds` is how long the program may take, 5 to 50.
Codes: `wrong_key` `no_store` `store_busy` `store` `store_keys` (from 1.2.1: an S3 storage refuses the keys; before it was `store`) `too_slow` `address_unknown` `no_connection` `damaged` `hidden` `not_held` `exists`.

### One file out of pieces (from 1.4.0)

For uploads that go on after a break. Upload the pieces through Wings into `.files-uploads/<a UUID>/`, named by numbers, then:

```php
$job = $program->join($uuid, [['name' => '00000', 'size' => 67108864, 'sum' => $sha256], …], 'backups/world.zip', replace: false);
```

Each piece is compared with its size and SHA-256 while it is written; one that is something else ends the job with `changed`. The file is written beside its place and appears as a whole
or not at all. Then the pieces go. When the job fails they stay for another try, so remove the folder yourself when nobody comes back. While it runs, the server needs room for both,
otherwise `no_room`. Two for the same file or the same pieces at once: the second is `busy`.

### Names with certificates

A name such as `map.example.com` in front of a port of the server, with https. Caddy gets the certificate from Let's Encrypt; for that the name has to lead
to the node, and ports 80 and 443 have to be reachable.

| call | |
|---|---|
| `names()` | list of `name`, `address`, `port`, `ready` (a valid certificate is there now), `leads_to` (addresses the internet knows for the name), `until` (unix time the certificate ends, or null), `issuer`, and the options: `to`, `password` (only true or false), `headers`, `by`, `silent` and `closed` (only true or false) |
| `setName($name, $port, $options)` | `$port` has to be an allocation of this server. Answers when Caddy has taken it; the certificate takes up to a minute more |
| `removeName($name)` | works for a server that is gone, too: it needs only its `uuid` and `node_id` |
| `Program::on($node)->allNames()` | every name on the node, also of servers that are gone: `name`, `server` (uuid), `address`, `port`, `to`, `password`, `headers`, `by`. Without `ready` and the other things that take time. Only if `options` holds `all`. Always the whole list: with more than 4 MB of names and headers it is `too_many`, never a part |

`$options`, all of them optional. A call always replaces the ones before; since `names()` never returns the hash, keep it if you want to change something else:

```php
[
    'password' => ['user' => 'map', 'hash' => password_hash($word, PASSWORD_BCRYPT, ['cost' => 10])],  // cost 12 at most; the server behind it never sees it
    'to' => 'example.com',                       // only sends people on (308, path and query stay) to another name of this server, which leads to a port
    'headers' => ['X-Frame-Options' => 'DENY'],  // 20 at most, no { }, and none that belong to the connection
    'by' => 'your-id',                           // who made it: a-z, 0-9 and -, 40 at most. names() gives it back, null if nobody said it. Only take off names that are yours
    'silent' => ['en' => '<html>…', 'ar' => '<html>…'],  // the page people see while nothing listens on the port (502), instead of an empty one
    'closed' => ['en' => '<html>…'],             // the same, but always (503): the name keeps its certificate and the server is never asked. For a pause, or a suspended server
]
```

`info()['proxy']` says what a node offers: `options` (missing with older programs; `password`, `to`, `headers`, and from 1.1.0 `by`, `all`, `silent` and `closed`; an older program ignores what it does not know, so look first), `names_per_server`, `certificates` (`public` or
`internal`), `http_port`, `https_port`.

**You have to make sure that the name belongs to the person.** The node gives a name to the first server that asks for it: it cannot know whose a name is. If a name still leads to this node from
earlier days, whoever asks first gets its visitors and a valid certificate. So before `setName`, let the person prove it, for example with a TXT record that holds a random word of yours, or allow only names
below a domain the administrator gave you. Check again before you bring back a name from an old list.

`silent` and `closed` are whole pages, by language in two or three letters: at most 10 with 8 KB each, `en` has to be there, and no { } in them, so styles go into `style=""` (16 MB for all names on a node, then
`too_big`). The visitor gets the language the browser names first, or else English. What the server itself answers, also an error, stays as it is. Escape every text in them that a person typed.

There is no limit for wrong tries at a `password`; Caddy has none of its own. Tell people to take a long one.

One name belongs to one server. A name others lead to cannot be removed first (`name_used`, `$trouble->detail` is the other one). The names of the panel and the node, the ones above them (`example.com` above
`panel.example.com`) and what the owner lists in `kept_names` are refused, or all that are not in `allowed_names`. A server has 25 names at most (`names_many`; the owner can change that).

A port has to be an allocation of the server **and** open for this on the machine: `server_ports` in the settings there holds the allocations from the day of the pairing. A new one is refused with `port_closed` until the
owner adds it with the command on the page Node, which also says which ports are missing; the sentence says so, show it.
Codes: `name` `name_kept` `name_taken` `name_used` `names_many` `port_kept` `port_closed` `proxy`.

### An answer while a server is off

The program never sits on the port of the server itself. Docker takes that port when Wings starts the container, and Wings also starts servers by itself after a
crash, so anything sitting there would make a start fail. Instead there is a **door** on a port the owner of the machine set aside (`motd_ports` in the
settings there): it hands every connection through while the server runs, and answers by itself while it does not. People reach it through that port, or through
an SRV record (`_minecraft._tcp.play.example.com`) that points to it.

| call | |
|---|---|
| `doors()` | `doors` (`port`, `address`, `to`, `text`, …), `ports` (first and last that were set aside), `free` (one nobody uses) |
| `setDoor($port, $to, $answer)` | `$to` is an allocation of the server; `$answer` is below |
| `freePort()` | from 1.3.0: a port for a new door, or a `Trouble`: `no_ports` or `no_port` |
| `removeDoor($port)` | |

Two words for two things. `no_ports`: the owner of the machine has set none aside; `whyNot('motd')` and `setDoor()` say it, also about older programs, and the command on the page Node mends it.
`no_port`: some are set aside, and all are in use; only the owner can choose more, in the settings of the machine. A program that knows no doors at all is `old`.
From 1.3.0 `info()` has `motd_ports` (first and last, or null) and `motd_used` (how many are in use), so a page about a node needs no server to ask.

```php
[
    'text' => 'Back at eight',            // for the list, 300 characters; this or `about`
    'about' => [                          // the whole answer for the list
        'description' => ['text' => 'Back at ', 'extra' => [['text' => 'eight', 'color' => '#ffaa00']]],
        'version' => ['name' => 'Asleep'],    // shown instead of the number of players; null: nothing
        'players' => ['online' => 0, 'max' => 20, 'sample' => ['a line', 'another one']],   // 12 lines at most
    ],
    'refusal' => 'Join again in a minute',    // for people who try to join: text, or a text component like `description`
    'icon' => null,                       // a PNG of 64 by 64, 16 KB, in base64
    'real_address' => false,
    'ask' => false,
    'names' => ['Alice', 'bob_1'],        // from 1.2.0, see below: who may join. Leave it out for everybody
    'stranger' => 'Only for friends',     // from 1.2.0: what all others read. Without it: `refusal`
]
```

A component has 8 KB at most, and the whole answer for the list 32000 bytes. The door also answers when the port is open already but the game behind it says nothing yet.

**`ask`: a fresh answer.** The program asks the panel when somebody comes and the last answer is older than 10 seconds. Register a class in `boot()`:

```php
Program::answerDoorsWith(Answers::class);   // class Answers implements Node\AnswersDoors
```

`answerDoor($server, $port, $kind, $name, $address)` gets `list` or `join`, and for `join` the name and address of the person (the name is unproven). It gives back
`text`, `about`, `refusal` and `icon`, or null for the stored answer. That one also counts when the panel does not answer within two seconds (`join`: four) or sends something
wrong. The answer to a join is shown to that person and to nobody else; the one for the list to everybody who looks in the next 10 seconds, so put no name into it.
People who knock often do not ask often: each door asks about three joins a second at most, about one in 10 seconds for an address and one in 2 seconds for a name. No door waits for another.

**`names`: only some may join.** At most 5000 names of players, capitals do not matter. Whoever is not on the list reads `stranger`, and the panel is not asked, so strangers cannot keep the others
from asking. An empty list means nobody. Set the door again when the list changes. Older programs refuse it, so look first: `in_array('names', $program->doors()['options'] ?? [], true)`.

**Say this where people switch it on:** to the server, all players who come through the door seem to come from the node. Bans by address then hit everybody or nobody, and the log of the server holds no
addresses worth keeping. `real_address` sends the real one (PROXY protocol),
which the server software has to understand and have switched on (Paper: `proxies.proxy-protocol`); a server without it then refuses everybody.
Java edition only. A door lets 40 connections of one address in at the same time and ends those where nobody says anything for three minutes. `$to` has to be in `server_ports` of the machine, as with names.
Codes: `port_kept` `port_closed` `port_taken` `icon`.

### Harmful files

`$program->scan($folder, $except, $prove)` returns a job that reads everything and changes nothing. Result: `files` (looked at), `left_out` (too big, not readable, or an archive that could be looked at only in part; from 1.2.0 `partly` says how many of the last), 
`early` (stopped at 1000 finds), `clamav` (it runs on the node and was asked, too) and `found`:

```php
['path' => 'plugins/a.jar', 'inside' => 'lib/b.jar!x.class', 'rule' => 'known', 'sure' => true, 'by' => 'rules']
```

`rule` is `test`, `miner`, `known` (marks of known families), `shell`, `web_shell` or `stealer`, or with `by` = `clamav` the name ClamAV uses. `sure` false means: a trick
harmful files use, look at it. No find does **not** mean clean. Say so.

From 1.2.0 on every scan proves itself, before the first file and after the last: in memory it gets one piece for each word of each rule, plain and in an archive, and has to see them all. If it does not,
the job fails with `blind` instead of finding nothing. If the file of the program was written over since its start, no job starts any more (`exchanged`), and `info()` has `exchanged: true`.
Give a word of your own (16 to 64 letters and digits) as `$prove` and it comes back in the result: `'proof' => ['word' => '…', 'rules' => ['miner' => true, …], 'archive' => true]`.
`whyNot('scan_prove')` is `old` for a program that cannot do this; then the word is not sent and there is no `proof`.

| call | |
|---|---|
| `moveAway($paths, $expect)` | takes files out of the server, at most 100, and returns them with their `id`. They no longer count for the server, so there is a limit: 2 GB and 1000 files (`away_full`; the owner can change that). `busy` while another call moves files of this server |
| `away()` | what was moved: `id`, `path`, `size`, `moved`, `modified`, `sha1` (null for files moved before 1.1.0) |
| `bringBack($id)`, `deleteAway($id)` | |

`$expect` moves a file only if it still is the one somebody looked at: `['plugins/a.jar' => ['sha1' => '…', 'size' => 123, 'modified' => 1700000000]]`, each of the three optional. The sum is made from the bytes
that are copied. If something differs, or somebody writes into the file meanwhile, it stays where it is and the call ends with `changed`. Files named before it in the same call have been moved already; to know for each,
name one per call. A server that runs could still swap the file in the moment between the last look and the removal: stop it first if that matters. Ask `whyNot('scan_expect')`; with an older program the call ends with `old`.

Only move what a person chose. Files that lie there for more than 30 days are shown to the administrator on the page Node, who can delete them: `bringBack` is `not_found` then.
While a scan runs, `now` is `?` for files the egg hides.

## Your tests

Without a node: put your own values into `Node\Trouble` and test what you show. With one: `whyNot()` is `null` on the panel
`byteprint-live1`.
