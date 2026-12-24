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
| `aim resetpassword NAME NEW` | there is no e-mail, so this is how a forgotten password is fixed |
| `aim broadcast TEXT` | a notice to everyone |

## Backups

Fly snapshots the volume daily and keeps snapshots for five days.  To take a copy by hand:

```sh
fly ssh console -C 'cat /data/aim.db' > aim-backup.db
```

SQLite runs in WAL mode, so for an exact copy stop the machine first or use the volume snapshot.

## Limits

One `shared-cpu-1x` machine with 512 MB is configured for 2000 people signed on at once (`maxsessions`).
Fly bills for the machine and the volume while they exist, used or not.
