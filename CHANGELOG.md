# Changelog

## 1.4.1

- Fetching many files over SFTP comes to its end: every file is closed again on the other machine. Before, one that allows 1024 open files (most do) let go of the connection after about a thousand files, and an import of more than five thousand gave up. The program on the node has to be updated for this, with the command on the page Node

## 1.4.0

Update the program on the machines to use these two; everything else goes on with the one that is there.

- `read()`: some bytes of one file, 4 MB at a time and 512 MB a minute for one server. Files 2.0 shows the end of a large log with it at once, follows it, and looks into archives that are too large to be loaded
- `join()`: puts a file together from pieces that were uploaded through Wings. Each piece is checked by size and SHA-256 while it is written, the file appears as a whole or not at all, and the disk limit of the server counts
- Both can be switched off for a machine like every other job, on the page Node or in its settings (`off`)
- Neither works for a server that is suspended, being installed or being moved. Links are not followed, and what the egg hides is not there
- Two files written at the same time whose very long names begin alike no longer share one unfinished file

## 1.3.3

- Every page of the panel starts faster: the addresses of Node are only read when somebody asks for them

## 1.3.2

- Questions from machines and the install script have request limits of their own; clicks elsewhere in the panel can no longer use them up, or the other way round
- Before a domain for web pages is added, the program sees when another program holds port 80 or 443, and Web Domains 1.0.1 says so, with what to do and the command that shows which program, instead of failing later
- Joining a server that is off waits up to 10 seconds for a busy panel, so the person reads that it is starting and not that it is off

## 1.3.1

- The install command looks for `bunzip2` first. On a small system without it, it used to stop in the middle: connected, but not running
- It also works where root's new files are closed to everybody else (`umask 077`): the program could not read its settings there

## 1.3.0

- Connecting sets 20 free ports aside for answers while a server is off (`motd_ports`), if there are none, and says which. `--no-motd-ports`, or a switch on the page, refuses it
- **Set up ports** on the page Node: one command that does the same on a machine that is connected already, and opens new allocations for names and answers
- The page says which ports of servers names and answers cannot lead to yet, before somebody runs into it
- `byteprint-node ports` on the machine changes only these two lines of the settings
- `no_ports` (none set aside) and `no_port` (all in use) are words of their own, `freePort()` gives a free one, `info()` has `motd_ports` and `motd_used`
- A storage that breaks a connection off after minutes is `too_slow`, no longer `store`
- `$seconds` of `backupFiles()` and `compareBackups()` holds for all steps together, so a storage that never answers is `too_slow` and not `silent`
- A new SFTP machine as a place for backups is always `host_unknown` with its key; now and then it was `store`, without the key
- Work in the background no longer lets the memory of the panel's queue grow from hour to hour

## 1.2.1

Update the program on every machine: with a prepared key of PuTTY the owner of one server could use up its memory, which ended it for all.

- Private keys: only OpenSSH, RSA, EC and PKCS #8 are read, one key per text. Keys of PuTTY are refused with a sentence that says how to convert them, and the program no longer contains the code that opened them
- Keys in the old encrypted format (`Proc-Type: 4,ENCRYPTED`) are refused, too: save them once more with `ssh-keygen -p -f <file>`
- A key that is refused is refused before the other machine is called
- A storage that is only slow is `too_slow`, no longer `store`. Wrong keys of an S3 storage are said after a second (`store_keys`), and an address that does not exist or does not answer is `address_unknown` or `no_connection`
- `tryPlace()`: the first look at a storage as a job, for one that needs minutes
- Switches in the dialogs that are off show their knob again

## 1.2.0

After a second look at the code. Update the program on every machine, too: the owner of one server could use up its memory or its places before.

- Everything whose size, number or time others decide has an end: finds and names in archives, listings of other machines, lists of backups, headers of names (`tests/limits.md` names all of them)
- Questions that are answered at once have places by kind, two for one server, and end after 60 seconds or when the caller goes away. Slow machines outside no longer take the places of search and sizes
- A stop and the end of the time also count while another machine says nothing
- An archive that could be looked at only in part counts in `left_out` of a scan, and in the new `partly`: "nothing found" is said only about what was really seen
- More than about 1500 backups at one place came back as an empty list. Now all come, or it says that there are too many
- A private key that asks for more than 1000 rounds of work, or is in the old encrypted format, is refused, and the program says how to save it again
- FTP servers without MLSD that keep quiet about names beginning with a dot (vsftpd as delivered) are asked for them, too; such files were missing without a word
- git and restic can read only what they need of /etc, and nothing of /proc. A server that swaps a folder for a link during its backup gets nothing from there
- A clone of git cannot grow past `keep_free_mb` any more
- Doors: who says nothing goes after 3 seconds, and each door keeps places of its own
- The answer to somebody who tries to join is for that person only. Before, everybody saw it for ten seconds, also in the list
- Each door has its own limits for questions to the panel, so a stranger cannot keep others from waking a server, or one door the others. New: `names` and `stranger`
- The list as versions before 1.7 and many programs ask for it is handed through, or answered while the server is off
- `allNames()` never gives a part of the names: a list over 4 MB is `too_many`
- One entry of a door or name that cannot be read no longer takes the others with it
- `--remove` finds out where the backups really are before it takes anything away, and takes nothing away when it is not sure. Half a download of the installer does nothing
- Signed releases are prepared (`byteprint-node update`, docs/releasing.md) and switched off until there is a key. The page says who decides about updates until then. A panel without https needs a yes for updates, too
- Every scan proves itself in memory, before the first file and after the last; one that cannot see its own test fails (`blind`)
- The program notices when its own file is written over while it runs, says so and starts no job any more (`exchanged`)

## 1.1.1 (the page; the program stays 1.1.0)

- A command to connect stays good for its 15 minutes, also when its window is closed or a choice changes. Only "New command" replaces it, and the page says so. One that has run out is not shown as good
- Before connecting: what is installed, what runs as root and what does not, services, ports and needs. Before an update: that it restarts and waits for running jobs
- The page names the extensions that use the program, also before disconnecting, with the command that takes the program off the machine
- A wrong clock and a program of another panel are states of their own, not "No answer"
- Long names break, quiet text is easy to read, no capitals, no movement for people who do not want it, no "1 days"
- When the words of the page do not come, it says so and offers to try again; a refused or failed question says why in its own window
- The installer says at every stop what to do next

## 1.1.0

After a careful audit. Update the program on every machine, too: the page Node shows the command.

- Pairing runs as root, but does nothing as root any more in folders the user of the servers owns
- The code of the pairing no longer stands in the list of programs, works at once, and a new one ends the one before
- Connections without a token have few seats, a few seconds and a limit for each address, so nobody can shut the panel out
- A token is used up for good, also when its question comes slowly or the clock is set back
- All jobs share one count of what is free on the disk, and a fetched archive counts until it is gone
- Names and doors lead only to ports in `server_ports`; the names above those of panel and machine are kept; a limit for each server; `allowed_names`
- Files moved away have a limit for each server, and the page asks about old ones
- Doors have a limit for each address and close when nobody says anything
- While restic writes into a server it can write nowhere else. Hidden files cannot be named, or brought from another server
- Fetches and slow jobs no longer hold up all others, and servers take turns
- `--remove` also takes certificates away, gives the folder of the servers its old rights back, and says what stays
- A backup says what it does not hold, a restore can refuse to lose what no backup holds, and names with odd characters mean exactly one file
- An update waits for running jobs and changes the files only then
- For extensions: `sizes()` without hidden files, `allNames()`, and for names `by` and own pages while a server is off or closed (`silent`, `closed`); `moveAway()` only if the file is still the one that was looked at
- `byteprint-node licences` shows the work of others in the program

## 1.0.0

- The program `byteprint-node` for x86_64 and arm64, connected with one command
- Search, folder sizes, fetching from SFTP, FTP, archives and git, backups with restic, names with certificates through Caddy, an answer for the server list while a server is
  off, and a look for harmful files
- The page Node for administrators, and the class `Node\Program` for other extensions
