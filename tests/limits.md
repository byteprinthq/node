# Everything that others decide, and where it ends

Every place where a size, a number or a time comes from the files of a server, from another machine or from whoever asks. With a new one, add a line and a test.
"Unit" is `cargo test`; the scripts are in this folder.

| Place | Limit | At the limit | Tested by |
|---|---|---|---|
| **Files of a server** | | | |
| Names in one folder (`beneath.rs` walk) | read in parts, 32 MB for all folders of the way together | goes on with the next part, nothing is lost | unit |
| Folders in folders | 100 | counted as `unread` | unit |
| Files with several names (`Twice`) | 1 million remembered | counted twice after that | |
| Scan: size of a file | `read_mb` | `left_out` | unit |
| Scan: finds | 1000, 4 MB | ends there, `early` | unit, greedy.sh |
| Scan: name in an archive | 500 bytes for each level, 3 levels | cut, with `…` | unit, greedy.sh |
| Scan: one archive | 100 000 entries, 8 MB for their list, 256 MB unpacked, 2 × `read_mb` in memory | `partly`, and counted in `left_out` | unit |
| Scan: moving away | 100 at once, `away_mb`, 1000 files, 10 minutes | `away_full`, `too_slow` | unit |
| Search | `read_mb` for a file, 5000 hits, the time of the question | `early` | unit |
| Sizes | 2000 entries, 200 biggest files, the time of the question | `more`, `early` | unit |
| Backup: names with line breaks | 100 000 bytes | stay in the backup and are named in `kept_in` | unit |
| Backup: paths left out | 16 MB | the same | unit |
| Backup: lists in a result | 5000 names and 4 MB each, with the whole number | cut | holes.sh |
| **Backups at a place** | | | |
| List of all backups | 16 MB of restic's answer | `too_many`, never a part of it or an empty list | unit |
| Files that are compared before an exact restore | 1.8 million | `too_many`, nothing is changed | |
| Line of restic's output | 256 KB, 32 lines waiting | `too_many`, never half a line | unit |
| Files of one folder, changes | 5000, 2000, 4 MB | `more` | more.sh |
| **Another machine** | | | |
| Addresses of a name | 32 | the rest is not used | |
| SFTP and FTP: a listing | 96 MB of names for a fetch, 16 MB for a look, 10 minutes for a folder | `too_many`, `too_slow` | unit, greedy.sh |
| FTP: one line | 8 KB | `too_many` | unit |
| SFTP: an answer longer than asked for | 0 | `no_connection` | |
| SFTP: work a private key asks for | 1000 rounds, 16 KB; only four kinds are read | `key`, with what to do | unit, keys.sh |
| SFTP: memory a key of PuTTY asks for | none is read | `putty_key`, with what to do | unit, keys.sh |
| Waiting for an answer | a stop and the end of the time are felt within a second | `stopped`, `too_slow` | unit |
| A file that grows while it comes | the free space of the server and the machine | `no_room`, `disk_full` | unit |
| Archive: list of a zip | `files`, 48 MB; lists over 8 MB one at a time | `too_many` | unit |
| Archive: names of a tar | 4 KB, not kept in memory | `left_out` | unit |
| Archive: unpacked size | what fits into the server and onto the disk | `bomb`, `no_room` | unit |
| Git: branches and tags of a look | 5000 each, 250 bytes a name, 40 s | cut | |
| Git: a clone | free space of the server and `keep_free_mb`, looked at 3 times a second; 512 MB of memory | `no_room`, `disk_full` | |
| Answer of the panel, of Caddy | 64 KB | refused | |
| ClamAV's answer | 1000 bytes | cut | |
| **Whoever asks** | | | |
| Without a token | 64 seats, 16 for an address, 5 s | the oldest goes | crowd.php |
| Body of a question | 1 MB | 413 | unit |
| Quick questions | files 4, moving 3, outside 8, backups 4 at once; 2 for one server; 6 more wait up to 8 s | `busy` | unit, greedy.sh |
| Time of a quick question | 60 s, about backups 55 s, and until the caller goes away | stopped, or `too_slow` | unit, greedy.sh, places.sh |
| One step at a storage | 50 s, in a job 300 s; without any connection 10 s | `too_slow`, or why there is no connection | places.sh |
| Jobs | `jobs`, 50 at the same time with those that wait, `job_hours` | `busy`, `too_slow` | unit |
| Jobs that ended | 50 for a server, 7 days; results over 8 KB stay on the disk | the oldest go | unit |
| Every list in an answer (`few.rs`) | 4 MB | `more` | unit |
| Names of the proxy | 2000, `names_per_server`, 16 MB of pages and headers | `too_many`, `too_big` | unit, proxy.sh |
| **Players at a door** | | | |
| Before they say what they want | 512 for all doors, 40 for an address, 3 s | the oldest goes | unit |
| Afterwards | 16 for each door and 1024 for all, 40 for an address | closed | unit |
| One packet | 4 KB | closed | unit |
| Questions to the panel | for each door: joins 3 in a second, 1 in 10 s for an address, 1 in 2 s for a name; the list once in 10 s | what everybody may read | unit |
| Names of a door | 5000 of 16 letters | `question` | unit |
