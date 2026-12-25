# Operations

## Run it locally

```sh
sudo apt-get install tcl8.6-dev
./run-dev.sh            # http://localhost:8000
```

Or in the production container:

```sh
docker build -t aimoxide .
docker run --rm -p 8000:8080 -e AIMOXIDE_URL=http://localhost:8000 aimoxide
```

`nsconfig.tcl` lists every environment variable.

## Fly.io: first deploy

App names are global on Fly.  If `aimoxide` is taken, pick another and change `app` and
`AIMOXIDE_URL` in `fly.toml`.

```sh
fly auth login
fly apps create aimoxide
fly volumes create aim_data --app aimoxide --region iad --size 1 --yes
fly deploy --ha=false
```

`--ha=false` matters: presence lives in memory, so two machines would be two separate
worlds ([ADR 0004](adr/0004-one-machine.md)).  Check with `fly scale show`; it must say one machine.

### Deploy from GitHub

`.github/workflows/deploy.yml` deploys `main` each time CI passes on it, once the repository has a token:

```sh
fly tokens create deploy --app aimoxide | gh secret set FLY_API_TOKEN --repo madmax983/aimoxide
```

Without the secret the workflow does nothing.  A deploy signs everyone off for a few seconds.

## Who may register

| Setting | Effect |
|---|---|
| `AIMOXIDE_REGISTRATION=open` | anyone (the default) |
| `AIMOXIDE_REGISTRATION=invite` and secret `AIMOXIDE_INVITE_CODE` | people with the code |
| `AIMOXIDE_REGISTRATION=closed` | nobody |

```sh
fly secrets set AIMOXIDE_INVITE_CODE='something long'
```

Then change `AIMOXIDE_REGISTRATION` in `fly.toml` and deploy.

## Administration

The control port is AOLserver's `nscp`: a Tcl prompt inside the running server.  It is
off until there is an administrator password, and listens on loopback only, so reaching it takes
`fly ssh` access first:

```sh
fly secrets set AIMOXIDE_ADMIN_PASSWORD='...'
fly ssh console --pty -C 'telnet 127.0.0.1 9999'
```

Log in as `admin`.  Only the first 8 characters of the password count: `nscp` uses the
original `crypt(3)`.  `fly ssh` is the real lock here.

| Command | |
|---|---|
| `aim stats` | who and how many |
| `aim online` | screen names signed on |
| `aim whois NAME` | account and session |
| `aim kick NAME ?REASON?` | sign someone off |
| `aim ban NAME`, `aim unban NAME` | shut someone out, and end their session |
| `aim resetpassword NAME` | prints a new random password for them; there is no e-mail, so this is how a forgotten one is fixed |
| `aim broadcast TEXT` | a notice to everyone |

These are Tcl commands: put braces round anything with a space in it, as in `aim ban {Sk8er Boi}`,
`aim kick {Sk8er Boi} {no spamming}` or `aim broadcast {Going down at 5}`.  A screen name also works
without its spaces: `aim ban sk8erboi`.

## Backups

Fly snapshots the volume daily and keeps snapshots for five days.  To make one now, take the volume's id
from the list:

```sh
fly volumes list
fly volumes snapshots create VOLUME_ID
```

To have a copy of your own, while the server runs:

```sh
fly ssh console -C "sqlite3 /data/aim.db '.backup /tmp/backup.db'"
fly ssh sftp get /tmp/backup.db aim-backup.db
fly ssh console -C 'rm /tmp/backup.db'
```

Do not copy `aim.db` itself: the latest changes, on a young server all of them, are in `aim.db-wal`.
The copy has everyone's password hashes and buddy lists in it, so keep it somewhere safe.

### Restore

From a snapshot, make a new volume.  A machine keeps the volume it has, so the old ones have to go before
a deploy picks up the new one:

```sh
fly volumes snapshots list OLD_VOLUME_ID
fly volumes create aim_data --snapshot-id SNAPSHOT_ID --region iad --size 1
fly machine destroy --force MACHINE_ID
fly volumes destroy OLD_VOLUME_ID
fly deploy --ha=false
```

From a copy, put it in place and restart at once (this signs everyone off):

```sh
fly ssh sftp put aim-backup.db /data/restore.db
fly ssh console -C "sh -c 'cd /data && rm -f aim.db-wal aim.db-shm && mv restore.db aim.db'"
fly machine restart
```

## Limits

One `shared-cpu-1x` machine with 512 MB is configured for 2000 people signed on at once (`maxsessions`).
Fly bills for the machine and the volume while they exist, used or not.
