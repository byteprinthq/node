# Node

A small program that runs beside Wings and does what Wings cannot: search through all files of a server, show what takes the space, bring files over from
another host, make encrypted backups, put names with certificates in front of ports, and look for harmful files. Other extensions use it. Wings stays as it is.

Made by [Zrzur](https://zrzur.com), part of [Byteprint](https://github.com/byteprinthq): extensions and a new look for Pterodactyl v2.

![The page Node with a connected machine and a switch for each thing it can do](art/page.webp)

## What you get

By itself this extension has one page, for administrators: every node, whether its program answers, which version it is, what it can do there, and a switch for
each of these things. What people see comes from other extensions that use it.

| | |
|---|---|
| Search | text and names over all files of a server, with results as they are found |
| Folder sizes | what takes the space |
| Parts of files | the end of a large log at once, and archives too large to be loaded |
| Uploads in pieces | a large upload goes on after a break and becomes one file |
| Fetch files | from SFTP, FTP (with TLS), an archive or git; goes on after a break |
| Backups | with [restic](https://restic.net): encrypted, only what changed, in a folder of the node, S3 or SFTP; whole or single files back |
| Names with certificates | `map.example.com` in front of a port, with [Caddy](https://caddyserver.com) |
| Answer while off | the server list of Minecraft (Java) shows your text while a server is off |
| Look for harmful files | a few simple rules, and ClamAV if you have it; reports only |

You write extensions? [docs/for-extensions.md](docs/for-extensions.md) is for you.

## Every feature in pictures

### Add parts and update

The page shows the command for the machine. Backups and names with certificates are added with a switch.

![The box with the command that updates the program on a machine](art/update.webp)

### Disconnect a machine

The question names the extensions that then stop on this node, and shows the command that removes the program.

![The question before a node is disconnected](art/cut.webp)

### In Arabic and on a phone

<img src="art/arabic.webp" width="66%" alt="The page Node in Arabic, from right to left"> <img src="art/phone.webp" width="26%" alt="The page Node on a phone">

## Install

    byp install https://github.com/byteprinthq/node

You need Pterodactyl v2 and [byp](https://github.com/byteprinthq/byteprint). Without byp: take the `.byp` file from the newest release, rename it to
`.pteroext` and upload it under Admin, Extensions.

Then open **Admin, Node**, press **Connect** and run the command it shows on the machine where Wings runs. It works once, for 15 minutes. Type the address
your panel comes from, too, if it is always the same: then nobody else can even connect. The panel has to reach
the machine on port 8446. To update, run the command again that the page shows then.

The machine needs Linux with systemd on x86_64 or arm64. Backups and git need Linux 6.2 or newer. Wings in Docker works, too:
[docs/machine.md](docs/machine.md).

Seven languages: English, Arabic, German, French, Spanish, Russian, Chinese. The panel takes the word in its menu from the package, so that one stays
English unless the extension [Languages](https://github.com/byteprinthq/languages) is installed.

## Settings

What is switched on for a node is on the page. Everything else is a file on the machine, `/etc/byteprint-node/config.toml`, which the panel cannot change: limits,
private networks that may be reached after all, names and ports nobody may take. [docs/machine.md](docs/machine.md) explains each line.

## Rights

The page is for administrators only. This extension gives nobody else anything; the extensions that use it have rights of their own.

## How it is kept safe

This program can open everybody's files, so:

- It does only what your panel signed: every question is signed for one node, one action, one server and exactly these words, and works once, for 30 seconds. The key was made
  when you connected the machine and is not the one of Wings.
- It is not root. It runs as the user the servers belong to, without any special rights, and the kernel keeps it to the folder of the servers and two of its own.
- It never follows links, so a server cannot lead it out of its folder.
- Names lead only to ports of servers, never to a database of the machine.
- git and restic run in a box that sees one server only. Addresses a person types may not lead into your own network.
- The panel knows the program by its key. The browser never talks to it.

## What leaves your panel

Nothing of yours. The machine fetches restic and Caddy from github.com if you tick them, and compares them with fixed sums. When somebody uses it, the node connects to the
address that person typed. With names, Caddy asks Let's Encrypt for certificates, and the names become public there, as with every certificate.
If another extension wants fresh words for a server that is off, the node asks your own panel, and tells it the name and address of whoever tries to join.

## Limits

- The rules for harmful files find known things and usual tricks. No find does not mean clean.
- Backups of a running server are like those of Wings: files that change meanwhile may not fit together.
- The answer while a server is off uses a port of its own, never the port of the server. That way it can never keep a server from starting.
- Whoever controls the panel controls what the installer does on the machine, and that runs as root. The same is true for updates until releases are signed
  ([docs/releasing.md](docs/releasing.md)). The program itself then still keeps to its own settings.
- A page behind a password of a name has no limit for wrong tries: Caddy has none of its own. Take a long password.
- A password for a backup that is lost cannot be replaced by anybody.

## Remove it

Run the installer on each machine with `--remove`, then remove the extension:

    curl -fsSL https://your-panel/extensions/node/install.sh | sudo sh -s -- --remove
    byp remove node

Servers, files and backups stay. Everything else goes, also keys and certificates, and the command says so.

## Build it yourself

    daemon/build.sh     # the program, for both kinds of machine, in Docker
    daemon/dev.sh cargo test
    byp dev

The work of others inside the program, with its licences, is in [THIRD-PARTY.md](THIRD-PARTY.md) and in `byteprint-node licences`.

## Made by Zrzur

This is part of [Byteprint](https://github.com/byteprinthq), a volunteer project by [Zrzur](https://zrzur.com), the open-source group chat for friends and communities.
Questions and wishes: the issues here, or the [Zrzur server](https://zrzur.cc/zrzur).

restic (BSD-2-Clause) and Caddy (Apache-2.0) are programs of their own and are fetched from their makers.

## Licence

[PolyForm Perimeter 1.0.0](LICENSE). Copyright (c) 2026 [Zrzur](https://zrzur.com). In plain words (the licence itself is what counts):

- You may use it for free, also on a panel you earn money with.
- You may read the code, change it for yourself, and send changes back.
- You may not sell it, sell a changed version, or offer something in its place, not even for free.
- The notice with our name stays in every copy.
- Parts that came from others keep their own licence. They are named in the file.

The source is open to read; it is not "open source" in the sense of the Open Source Initiative, because of the third point.
