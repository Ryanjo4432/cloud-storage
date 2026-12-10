# cloud-storage

A small cold/archival object storage gateway written in Rust.

The idea is simple: you keep a lot of data, most of it rarely read. Hot
objects live on fast local disk, older ones get pushed down to a cheaper
"cold" tier, and the really old stuff lands in an archive tier that mimics
how tape/offline storage behaves (slower, needs a restore step).

It speaks a small S3-flavoured model — buckets and keys — and keeps a JSON
catalog so you can list and stat objects without walking the whole tree.

## Why

I was tired of hand-rolling scripts to shuffle backups between disks, so I
turned it into a proper tool with lifecycle rules instead of cron hacks.

## Build

```
cargo build --release
```

## Usage

```
coldstore put mybucket photos/2021.tar ./2021.tar
coldstore ls mybucket
coldstore stat mybucket photos/2021.tar
coldstore tier mybucket photos/2021.tar archive
coldstore get mybucket photos/2021.tar ./out.tar
coldstore lifecycle run        # apply age rules from config
```

Config lives in `coldstore.toml` next to the data root (see the sample).

## Tiers

| tier    | backing            | read latency |
|---------|--------------------|--------------|
| hot     | local SSD dir      | immediate    |
| cold    | separate HDD dir   | immediate    |
| archive | "offline" dir      | needs restore|

Archive objects can't be read directly — you call `restore` first, which
copies them back up to cold with an expiry.

## Status

Works for my own use. Not hardened for anything serious yet.
