<?php

declare(strict_types=1);

namespace Node;

use Generator;
use Illuminate\Support\Facades\Auth;
use Illuminate\Support\Facades\Cache;
use Illuminate\Support\Str;
use Pterodactyl\Models\Node;
use Pterodactyl\Models\Server;
use Pterodactyl\Models\User;
use Throwable;

/**
 * The program beside Wings, for one server (or for a whole node). This is the class other extensions use;
 * docs/for-extensions.md explains every call. Rights of people are not checked here: check them before you call.
 */
final class Program
{
    /** The oldest program this extension can talk to. */
    public const string OLDEST = '1.0.0';

    /** The one that comes with this extension. The page can be newer. */
    public const string VERSION = '1.4.1';

    /** Bytes of one answer. The longest honest ones have about two million. */
    private const int MOST = 16 * 1024 * 1024;

    /** @var array<class-string<AnswersDoors>, class-string<AnswersDoors>> */
    private static array $answerers = [];

    private function __construct(private readonly Link $link, private readonly ?Server $server) {}

    public static function of(Server $server): self
    {
        return new self(new Link($server->node), $server);
    }

    public static function on(Node $node): self
    {
        return new self(new Link($node), null);
    }

    /** Can this job be done here now? Remembered for a minute, so it may be asked for every page. */
    public function can(string $job): bool
    {
        return $this->whyNot($job) === null;
    }

    /**
     * Why it cannot be done: `missing` (no program on this node), `silent` (it does not answer), `old`, `switched_off`
     * `not_there` (something it needs is not installed) or `no_ports` (none were set aside for doors). Nothing when all is well. Parts that came later have words
     * of their own, such as `sizes_hidden`: an older program does not know them and is `old`.
     */
    public function whyNot(string $job): ?string
    {
        if (! $this->link->isMade()) {
            return 'missing';
        }
        $whole = explode('_', $job)[0];
        if (in_array($whole, $this->link->off(), true)) {
            return 'switched_off';
        }
        $info = Cache::remember($this->cacheKey(), 60, function (): array {
            try {
                return $this->info();
            } catch (Trouble $trouble) {
                return ['trouble' => $trouble->reason];
            }
        });

        return match (true) {
            isset($info['trouble']) => $info['trouble'],
            in_array($whole, $info['off'] ?? [], true) => 'switched_off',
            ! array_key_exists($job, $info['can'] ?? []) => 'old',
            empty($info['can'][$job]) => $whole === 'motd' ? 'no_ports' : 'not_there',
            default => null,
        };
    }

    /** Forget what was remembered: after a change, or before a person tries again. */
    public function lookAgain(): self
    {
        Cache::forget($this->cacheKey());

        return $this;
    }

    /** @return array<string, mixed> version, what it can do, limits, and from 1.3.0 `motd_ports` (first and last, or null) and `motd_used` */
    public function info(): array
    {
        $info = $this->ask('info', [], 6);
        if (! is_string($info['version'] ?? null) || ($info['api'] ?? 0) !== 1 || version_compare($info['version'], self::OLDEST, '<')) {
            throw new Trouble('old');
        }

        return $info;
    }

    /**
     * Text and names over all files. Hits come one by one, as they are found; the generator returns how it ended.
     *
     * @param  array<string, mixed>  $question
     * @return Generator<int, array<string, mixed>, mixed, array<string, mixed>>
     */
    public function search(array $question): Generator
    {
        $this->need('search');
        $rest = '';
        foreach ($this->send('search', $question + ['hidden' => $this->hidden()], (int) ($question['seconds'] ?? 20) + 10, self::MOST * 4) as $bytes) {
            if (strlen($rest) > self::MOST) {
                throw new Trouble('silent');
            }
            $lines = explode("\n", $rest.$bytes);
            $rest = array_pop($lines);
            foreach ($lines as $line) {
                $line = json_decode($line, true);
                if (isset($line['problem'])) {
                    throw Trouble::from($line['problem']);
                }
                if (isset($line['end'])) {
                    return $line['end'];
                }
                yield $line;
            }
        }

        // The connection ended before the search did.
        throw new Trouble('silent');
    }

    /**
     * What is directly below the folder, each with everything in it, biggest first. What the egg hides is in no number.
     *
     * @param  list<string>  $except  what else not to count, lines like in a .gitignore
     * @return array<string, mixed>
     */
    public function sizes(string $folder = '', int $biggest = 20, int $seconds = 30, array $except = []): array
    {
        $this->need('sizes');
        $out = array_filter(['hidden' => $this->hidden(), 'except' => $except]);
        // An older program would count them, and so tell that they are there.
        if ($out !== [] && ($reason = $this->whyNot('sizes_hidden')) !== null) {
            throw new Trouble($reason);
        }

        return $this->ask('sizes', ['folder' => $folder, 'biggest' => $biggest, 'seconds' => $seconds] + $out, $seconds + 10);
    }

    /**
     * Looks at a source before anything is fetched: folders and files (SFTP, FTP), kind and size (archive), branches (git).
     *
     * @param  array<string, mixed>  $source
     * @return array<string, mixed>
     */
    public function look(array $source, string $folder = ''): array
    {
        $this->need('fetch');

        return $this->ask('fetch/look', ['source' => $source, 'folder' => $folder], 55);
    }

    /**
     * Brings files into the server.
     *
     * @param  array<string, mixed>  $source
     * @param  array<string, mixed>  $options  folder, names, to, replace, unwrap
     * @return string the id of the job
     */
    public function fetch(array $source, array $options = []): string
    {
        $this->need('fetch');

        return $this->ask('fetch', ['source' => $source, 'hidden' => $this->hidden(), 'disk' => (int) $this->server?->disk] + $options)['job'];
    }

    /**
     * The backups of this server at a place, newest first. `$place` is `['store' => […], 'password' => '…']`.
     *
     * @param  array<string, mixed>  $place
     * @param  string|null  $from  uuid of another server whose backups are meant; check that the person may see them
     * @return list<array<string, mixed>>
     */
    public function backups(array $place, ?string $from = null): array
    {
        $this->need('backup');

        return $this->ask('backup/list', ['place' => $place, 'from' => $from], 58)['backups'];
    }

    /**
     * Every server with backups at this place, also those that are gone. For Program::on($node).
     *
     * @param  array<string, mixed>  $place
     * @return list<array{server: string, backups: int, time: string, tags: list<string>}>
     */
    public function backupServers(array $place): array
    {
        $this->need('backup');

        return $this->ask('backup/hosts', ['place' => $place], 58)['servers'];
    }

    /**
     * Can this place be read and written? Throws what is wrong. Makes the place if nothing is there. For Program::on($node).
     *
     * @param  array<string, mixed>  $place
     * @return bool whether it was made just now
     */
    public function testPlace(array $place): bool
    {
        $this->need('backup');

        return $this->ask('backup/test', ['place' => $place], 58)['made'];
    }

    /**
     * testPlace() and backupServers() as one job, for a storage that is slow or far away: it may take minutes. For Program::on($node).
     * Program::on($node)->job($id) follows it; its result is `made` and `servers`. An older program is `old`: ask testPlace() then.
     *
     * @param  array<string, mixed>  $place
     * @return string the id of the job
     */
    public function tryPlace(array $place): string
    {
        $this->need('backup');
        if (($reason = $this->whyNot('backup_try')) !== null) {
            throw new Trouble($reason);
        }

        return $this->ask('backup/try', ['place' => $place])['job'];
    }

    /**
     * What changed from backup `$old` to backup `$new`.
     *
     * @param  array<string, mixed>  $place
     * @return array{changes: list<array{string, string}>, added: int, removed: int, changed: int, more: bool}
     */
    public function compareBackups(array $place, string $old, string $new, ?string $from = null, int $seconds = 50): array
    {
        $this->need('backup');

        return $this->ask('backup/compare', ['place' => $place, 'ids' => [$old, $new], 'from' => $from, 'hidden' => $this->hidden()] + $this->seconds($seconds), $seconds + 8);
    }

    /**
     * Puts a file, or a folder as a zip file, from a backup into the server as the new file `$to`.
     *
     * @param  array<string, mixed>  $place
     * @return string the id of the job
     */
    public function pack(array $place, string $id, string $path, string $to, ?string $from = null): string
    {
        $this->need('backup');

        return $this->ask('backup/pack', ['place' => $place, 'id' => $id, 'path' => $path, 'to' => $to, 'from' => $from, 'hidden' => $this->hidden(), 'disk' => (int) $this->server?->disk])['job'];
    }

    /**
     * What lies in a folder of a backup.
     *
     * @param  array<string, mixed>  $place
     * @return array<string, mixed>
     */
    public function backupFiles(array $place, string $id, string $folder = '', ?string $from = null, int $seconds = 50): array
    {
        $this->need('backup');

        return $this->ask('backup/files', ['place' => $place, 'id' => $id, 'folder' => $folder, 'from' => $from, 'hidden' => $this->hidden()] + $this->seconds($seconds), $seconds + 8);
    }

    /**
     * Saves everything, except what `$ignored` names (lines like in .pteroignore).
     *
     * @param  array<string, mixed>  $place
     * @param  list<string>  $ignored
     * @param  list<string>  $tags
     * @return string the id of the job
     */
    public function backup(array $place, array $ignored = [], array $tags = []): string
    {
        $this->need('backup');

        return $this->ask('backup', ['place' => $place, 'ignored' => $ignored, 'tags' => $tags])['job'];
    }

    /**
     * Brings back everything, or only `$paths`. Stop the server first. `$exact` also deletes what is not in the backup.
     *
     * @param  array<string, mixed>  $place
     * @param  list<string>  $paths
     * @param  array{to?: string, overwrite?: 'always'|'newer'|'never', from?: string, verify?: bool, guard?: array{place: array<string, mixed>, id: string, let_go?: string, own?: list<string>}}  $options
     * @return string the id of the job
     */
    public function restore(array $place, string $id, array $paths = [], bool $exact = false, array $options = []): string
    {
        $this->need('backup');

        return $this->ask('backup/restore', ['place' => $place, 'id' => $id, 'paths' => $paths, 'exact' => $exact, 'hidden' => $this->hidden(), 'disk' => (int) $this->server?->disk] + $options)['job'];
    }

    /**
     * Deletes these backups: `['ids' => […]]`, or all that no rule keeps: `['keep' => ['last' => 3, 'daily' => 7]]`.
     *
     * @param  array<string, mixed>  $place
     * @param  array<string, mixed>  $which
     * @return string the id of the job
     */
    public function forget(array $place, array $which): string
    {
        $this->need('backup');

        return $this->ask('backup/forget', ['place' => $place] + $which)['job'];
    }

    /** May files be written into this server? Not before it was started for the first time. */
    public function isReady(): bool
    {
        $this->need('backup_exact');

        return (bool) $this->ask('backup/ready', [])['ready'];
    }

    /**
     * Writes tags onto backups and takes others off. Each of them has another id afterwards.
     *
     * @param  array<string, mixed>  $place
     * @param  list<string>  $ids
     * @param  list<string>  $add
     * @param  list<string>  $remove
     * @return string id of the job. Its result: `ids`, the new id for each old one
     */
    public function tag(array $place, array $ids, array $add = [], array $remove = []): string
    {
        $this->need('backup_exact');

        return $this->ask('backup/tag', ['place' => $place, 'ids' => $ids, 'add' => $add, 'remove' => $remove])['job'];
    }

    /**
     * Are the backups at this place whole? Reads `$read` percent of the data again.
     *
     * @param  array<string, mixed>  $place
     * @return string the id of the job
     */
    public function check(array $place, int $read = 0): string
    {
        $this->need('backup');

        return $this->ask('backup/check', ['place' => $place, 'read' => $read])['job'];
    }

    /** @return list<array<string, mixed>> names in front of this server: name, address, port, ready, leads_to, until, issuer, to, password, headers, by, silent, closed */
    public function names(): array
    {
        $this->need('proxy');

        return array_map(self::complete(...), $this->ask('proxy', [], 15)['names']);
    }

    /**
     * Every name on a node, also of servers that are gone. For Program::on($node). Whether a name works is not looked at.
     *
     * @return list<array<string, mixed>> name, server (uuid), address, port, to, password, headers, by
     */
    public function allNames(): array
    {
        $this->need('proxy');

        $all = $this->ask('proxy/all', [], 15);
        // From 1.2.0 the program ends a list at 4 MB. Who gets a part of it would take the rest for gone.
        if (($all['more'] ?? 0) > 0) {
            throw new Trouble('too_many', detail: "The list of names on this node is too long. {$all['more']} are missing.");
        }

        return array_map(self::complete(...), $all['names']);
    }

    /**
     * Puts a name with a certificate in front of one of the server's own ports. The options replace the ones before.
     * The first server that asks gets a name: make sure first that the person owns it (docs/for-extensions.md says how).
     *
     * @param  array{password?: array{user: string, hash: string}|null, to?: string|null, headers?: array<string, string>, by?: string|null, silent?: array<string, string>|null, closed?: array<string, string>|null}  $options
     */
    public function setName(string $name, int $port, #[\SensitiveParameter] array $options = []): void
    {
        $this->need('proxy');
        $this->ask('proxy/set', ['name' => $name, 'options' => ['headers' => (object) ($options['headers'] ?? [])] + $options] + $this->port($port), 60);
    }

    public function removeName(string $name): void
    {
        $this->need('proxy');
        $this->ask('proxy/remove', ['name' => $name], 60);
    }

    /** @return array<string, mixed> doors of this server, the ports set aside, a free one of them, and from 1.2.0 `options` */
    public function doors(): array
    {
        $this->need('motd');

        return $this->ask('motd', []);
    }

    /**
     * A door on a port that was set aside. It leads to `$to`, a port of the server, and answers by itself while that is closed.
     *
     * @param  array<string, mixed>  $answer  text or about, refusal, icon, real_address, ask, names, stranger
     */
    public function setDoor(int $port, int $to, array $answer): void
    {
        $this->need('motd');
        $there = $this->port($to);
        // An allocation there could be given to a server, whose start would then fail.
        if ($this->link->node->allocations()->where('port', $port)->exists()) {
            throw new Trouble('port_kept');
        }
        try {
            $this->ask('motd/set', ['port' => $port, 'address' => $there['address'], 'to' => $to] + $answer);
        } catch (Trouble $trouble) {
            // Before 1.3.0 the program had one word for "not one of those set aside" and "none set aside".
            throw $trouble->reason === 'port_kept' && $this->lookAgain()->whyNot('motd') === 'no_ports' ? new Trouble('no_ports') : $trouble;
        }
    }

    /** A port for a new door. `no_ports`: none were set aside on the machine. `no_port`: all of them are in use. */
    public function freePort(): int
    {
        $doors = $this->doors();

        return $doors['free'] ?? throw new Trouble(($doors['ports'] ?? null) === null ? 'no_ports' : 'no_port');
    }

    /**
     * For boot(): this class knows what doors with `ask` say while their server is off.
     *
     * @param  class-string<AnswersDoors>  $class
     */
    public static function answerDoorsWith(string $class): void
    {
        self::$answerers[$class] = $class;
    }

    /**
     * The first one that knows an answer is right.
     *
     * @internal
     *
     * @return array<string, mixed>|null
     */
    public static function askForDoor(Server $server, int $port, string $kind, ?string $name, ?string $address): ?array
    {
        foreach (self::$answerers as $class) {
            $answerer = app($class);
            $answer = $answerer instanceof AnswersDoors ? $answerer->answerDoor($server, $port, $kind, $name, $address) : null;
            if ($answer !== null) {
                return $answer;
            }
        }

        return null;
    }

    public function removeDoor(int $port): void
    {
        $this->need('motd');
        $this->ask('motd/remove', ['port' => $port]);
    }

    /**
     * Looks for harmful files. Changes nothing.
     *
     * @param  list<string>  $except  what was looked at before and is fine, lines like in a .gitignore
     * @param  string|null  $prove  16 to 64 letters and digits that come back in `proof`; an older program is not told (whyNot('scan_prove'))
     * @return string the id of the job
     */
    public function scan(string $folder = '', array $except = [], ?string $prove = null): string
    {
        $this->need('scan');
        $proof = $prove !== null && $this->can('scan_prove') ? ['prove' => $prove] : [];

        return $this->ask('scan', ['folder' => $folder, 'except' => $except, 'hidden' => $this->hidden()] + $proof)['job'];
    }

    /**
     * Moves files out of the reach of the server. They can be brought back. With `$expect` only if a file still is the one
     * somebody looked at, otherwise `changed`; an older program is `old` then.
     *
     * @param  list<string>  $paths
     * @param  array<string, array{sha1?: string, size?: int, modified?: int}>  $expect  by path
     * @return list<array<string, mixed>>
     */
    public function moveAway(array $paths, array $expect = []): array
    {
        $this->need('scan');
        // An older program would move whatever lies there now.
        if ($expect !== [] && ($reason = $this->whyNot('scan_expect')) !== null) {
            throw new Trouble($reason);
        }
        $expect = array_map(static fn (array $one): object => (object) $one, $expect);

        return $this->ask('scan/away', ['paths' => $paths] + ($expect === [] ? [] : ['expect' => (object) $expect]), 55)['moved'];
    }

    /** @return list<array<string, mixed>> files that were moved away: id, path, size, moved, sha1 (null in old notes) */
    public function away(): array
    {
        $this->need('scan');

        return $this->ask('scan/kept', [])['away'];
    }

    public function bringBack(string $id): void
    {
        $this->need('scan');
        $this->ask('scan/back', ['id' => $id, 'disk' => (int) $this->server?->disk], 55);
    }

    public function deleteAway(string $id): void
    {
        $this->need('scan');
        $this->ask('scan/delete', ['id' => $id]);
    }

    /**
     * Deletes for good what was moved away longer ago than the owner of the machine wants. For Program::on($node).
     *
     * @return array{files: int, bytes: int}
     */
    public function clearAway(): array
    {
        $this->need('scan');

        return $this->ask('scan/clear', [], 55);
    }

    /**
     * Some bytes of one file, 4 MB at most: for the end of a large log, or for one part of an archive nobody wants to load as a whole. What the egg
     * hides is not there. So many bytes a minute, then it is `busy`. From 1.4.0; an older program is `old`.
     *
     * @param  int  $offset  below zero it is counted from the end
     * @return array{size: int, from: int, modified: int, bytes: string} the size of the whole file, where the bytes begin, and the bytes
     */
    public function read(string $path, int $offset, int $length): array
    {
        $this->needNow('read');
        $answer = $this->ask('read', ['path' => $path, 'offset' => $offset, 'length' => $length, 'hidden' => $this->hidden()]);
        $bytes = base64_decode((string) ($answer['data'] ?? ''), true);
        if ($bytes === false || ! is_int($answer['size'] ?? null) || ! is_int($answer['from'] ?? null) || strlen($bytes) > $length) {
            throw new Trouble('silent');
        }

        return ['size' => $answer['size'], 'from' => $answer['from'], 'modified' => (int) ($answer['modified'] ?? 0), 'bytes' => $bytes];
    }

    /**
     * Puts one file together from pieces that were uploaded through Wings into `.files-uploads/<upload>/`, checks each by size and SHA-256, and takes the
     * pieces away afterwards. The file appears as a whole or not at all. While it runs, the server needs room for both. When it fails, the pieces stay
     * for another try: whoever made them removes them. From 1.4.0; an older program is `old`.
     *
     * @param  string  $upload  a UUID
     * @param  list<array{name: string, size: int, sum: string}>  $pieces  names are digits; in their order
     * @param  bool  $replace  whether a file that is there may be replaced, otherwise `exists`
     * @return string the id of the job. Its result: `path` and `size`
     */
    public function join(string $upload, array $pieces, string $target, bool $replace = false, ?int $modified = null): string
    {
        $this->needNow('join');

        return $this->ask('join', ['upload' => $upload, 'pieces' => $pieces, 'target' => $target, 'replace' => $replace, 'modified' => $modified, 'hidden' => $this->hidden(), 'disk' => (int) $this->server?->disk])['job'];
    }

    /** @return array<string, mixed> the state of a job; `ended` is null while it runs */
    public function job(string $id): array
    {
        return $this->ask('job', ['id' => $id]);
    }

    /** @return list<array<string, mixed>> jobs of the last seven days, newest first */
    public function jobs(): array
    {
        return $this->ask('jobs', [])['jobs'];
    }

    /** Asks a job to stop. It ends within seconds; what was finished stays. */
    public function stop(string $id): array
    {
        return $this->ask('job/stop', ['id' => $id]);
    }

    /**
     * Shows a job as progress of the panel (`useExtensionJobProgress`) until it ends, then calls `$then` once.
     *
     * @param  class-string<WhenDone>|null  $then
     * @param  array<string, mixed>  $with  handed to `$then`; plain values, no secrets
     * @return string the id for useExtensionJobProgress
     */
    public function follow(string $job, string $extension, User $user, ?string $permission = null, ?string $then = null, array $with = []): string
    {
        return Follow::begin($this->server ?? throw new Trouble('question'), $job, $extension, $user, $permission, $then, $with);
    }

    /**
     * An older program does not say these.
     *
     * @param  array<string, mixed>  $name
     * @return array<string, mixed>
     */
    private static function complete(array $name): array
    {
        return $name + ['by' => null, 'silent' => false, 'closed' => false];
    }

    /**
     * An older program refuses a question with a word it does not know, and always takes 50 seconds at most.
     *
     * @return array{seconds?: int}
     */
    private function seconds(int $seconds): array
    {
        return $seconds === 50 || ! $this->can('backup_exact') ? [] : ['seconds' => $seconds];
    }

    /** Not for an older program, and not for a server that is suspended, installed or moved right now: Wings opens no files of it either. */
    private function needNow(string $job): void
    {
        $this->need($job);
        if (($reason = $this->whyNot($job)) !== null) {
            throw new Trouble($reason);
        }
        ($this->server ?? throw new Trouble('question'))->validateCurrentState();
    }

    private function need(string $job): void
    {
        if (! $this->link->isMade()) {
            throw new Trouble('missing');
        }
        if (in_array($job, $this->link->off(), true)) {
            throw new Trouble('switched_off');
        }
    }

    /** @return array{address: string, port: int} a port that belongs to this server, and nobody else's */
    private function port(int $port): array
    {
        $allocation = $this->server?->allocations()->where('port', $port)->first();

        return $allocation === null ? throw new Trouble('port_kept') : ['address' => (string) $allocation->ip, 'port' => $port];
    }

    /** @return list<string> files the egg hides from people */
    private function hidden(): array
    {
        return array_values(array_filter((array) ($this->server?->egg?->inherit_file_denylist ?? []), is_string(...)));
    }

    /**
     * @param  array<string, mixed>  $body
     * @return array<string, mixed>
     */
    private function ask(string $action, array $body, int $seconds = 20): array
    {
        $answer = json_decode(implode('', iterator_to_array($this->send($action, $body, $seconds), false)), true);

        return is_array($answer) ? $answer : throw new Trouble('silent');
    }

    /**
     * One question, over TLS to the key of the pairing. What comes back is handed on as it arrives.
     *
     * @param  array<string, mixed>  $body
     * @return Generator<int, string>
     */
    private function send(string $action, array $body, int $seconds, int $most = self::MOST): Generator
    {
        $text = json_encode((object) $body, JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_INVALID_UTF8_SUBSTITUTE);
        [$arrived, $whole] = ['', 0];
        $curl = curl_init($this->link->url().'/v1/'.$action);
        curl_setopt_array($curl, [
            CURLOPT_POSTFIELDS => $text,
            CURLOPT_HTTPHEADER => ['Authorization: Bearer '.$this->token($action, $text), 'Content-Type: application/json', 'Expect:'],
            CURLOPT_TIMEOUT => $seconds,
            CURLOPT_CONNECTTIMEOUT => 4,
            CURLOPT_PROTOCOLS => CURLPROTO_HTTPS,
            CURLOPT_PROXY => '',
            // The program is known by its key, not by an authority: another key ends the connection before anything is sent.
            CURLOPT_SSL_VERIFYPEER => false,
            CURLOPT_SSL_VERIFYHOST => 0,
            CURLOPT_PINNEDPUBLICKEY => 'sha256//'.$this->link->about()['pin'],
            CURLOPT_WRITEFUNCTION => function ($curl, string $bytes) use (&$arrived, &$whole, $most): int {
                // The machine belongs to somebody else, maybe: it must not fill the memory of the panel.
                $whole += strlen($bytes);
                if ($whole > $most) {
                    return 0;
                }
                $arrived .= $bytes;

                return strlen($bytes);
            },
        ]);
        $all = curl_multi_init();
        curl_multi_add_handle($all, $curl);
        try {
            do {
                curl_multi_exec($all, $running);
                $fine = curl_getinfo($curl, CURLINFO_RESPONSE_CODE) === 200;
                if ($fine && $arrived !== '') {
                    [$bytes, $arrived] = [$arrived, ''];
                    yield $bytes;
                } elseif ($running > 0) {
                    curl_multi_select($all, 0.5);
                }
            } while ($running > 0);
            $end = curl_multi_info_read($all)['result'] ?? CURLE_OK;
            if ($end === CURLE_SSL_PINNEDPUBKEYNOTMATCH) {
                throw new Trouble('other_key');
            }
            if ($end !== CURLE_OK) {
                throw new Trouble('silent');
            }
            if (! $fine) {
                $problem = json_decode($arrived, true);

                throw is_array($problem['problem'] ?? null) ? Trouble::from($problem['problem']) : new Trouble('silent');
            }
        } finally {
            curl_multi_remove_handle($all, $curl);
            curl_multi_close($all);
        }
    }

    /** For this node, this action, this server and these bytes, for 30 seconds, once. */
    private function token(string $action, string $body): string
    {
        $user = null;
        try {
            $user = Auth::user();
        } catch (Throwable) {
            // In the queue there is nobody.
        }
        $code = static fn (string $bytes): string => rtrim(strtr(base64_encode($bytes), '+/', '-_'), '=');
        $claims = array_filter([
            'aud' => $this->link->node->uuid,
            'scope' => 'byteprint-node/1',
            'iat' => time(),
            'exp' => time() + 30,
            'jti' => Str::random(32),
            'act' => $action,
            'srv' => $this->server?->uuid,
            'sum' => $code(hash('sha256', $body, true)),
            'usr' => $user instanceof User ? $user->uuid : null,
        ], static fn (mixed $value): bool => $value !== null);
        $signed = $code('{"alg":"EdDSA","typ":"JWT"}').'.'.$code(json_encode($claims, JSON_THROW_ON_ERROR));

        return $signed.'.'.$code(sodium_crypto_sign_detached($signed, $this->link->secret()));
    }

    private function cacheKey(): string
    {
        return 'node:info:'.$this->link->node->id;
    }
}
