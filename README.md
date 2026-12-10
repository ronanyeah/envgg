# envgg

Run commands with environment variables from `.env` files, with secrets resolved from your system keyring. A `.env` file lists a secret by name instead of containing its value, so it is safe to leave in your project.

## Install

Both options install a command called `envgg`. Choose one, using [cargo-binstall](https://github.com/cargo-bins/cargo-binstall):

```bash
# CLI and GUI manager (`envgg gui`), for desktops
cargo binstall --git https://github.com/ronanyeah/envgg envgg

# CLI only, for servers, containers and CI without display libraries
cargo binstall --git https://github.com/ronanyeah/envgg envgg-headless
```

Or download an archive for your platform from the [releases page](https://github.com/ronanyeah/envgg/releases): `envgg-<target>` is the full build and `envgg-headless-<target>` is the CLI only.

The headless build supports everything except `envgg gui`.

## Usage

### Run a command

Everything after `--` is the command to run. An optional environment before it picks the env file:

```bash
envgg -- npm start                         # .env
envgg development -- npm start             # .env.development
envgg p -- tsx src/index.ts                # .env.production
envgg --env-file .my-env -- npm start      # any other env file
envgg -l MY_SECRET -- npm build            # secret from the keyring (no .env file, repeatable)
envgg -l DB_URL=PROD_DB_URL -- npm build   # alias
```

| Environment | Short | File |
|---|---|---|
| `development` | `d` | `.env.development` |
| `staging` | `s` | `.env.staging` |
| `production` | `p` | `.env.production` |
| `test` | `t` | `.env.test` |
| `local` | `l` | `.env.local` |

The command's exit code is passed through. On Linux and macOS it also replaces envgg, so signals reach it directly. `envgg run` is an optional spelling of the same thing: `envgg run p -- npm start`.

If the command can't be run, envgg exits with 127 (not found) or 126 (not executable). It exits with 125 if envgg itself fails first, for example if the env file is missing.

### Manage secrets

```bash
envgg secrets      # list the secrets in the keyring
envgg set NAME     # add or update a secret
envgg delete NAME  # delete a secret (-y to skip the confirmation)
envgg gui          # open the GUI manager
```

`set` prompts for the value, or reads it from stdin when piped (`printf %s "$VALUE" | envgg set NAME`). The value is never taken as an argument, so it stays out of your shell history.

### Inspect and back up

```bash
envgg vars    # list the variable names used by the .env files in this folder
envgg fill    # replace every KEY and KEY=envgg:NAME line in .env with its plaintext keyring value
envgg export  # write all secrets as plaintext to .env.bak (-f to overwrite)
```

See [CLI.md](docs/CLI.md) for the full command reference.

## Env file format

```bash
# comment lines start with #
# a literal value, exported as FOO
FOO=123
# the keyring secret APP_SECRET, exported as APP_SECRET
APP_SECRET
# the keyring secret PROD_DB_URL, exported as DB_URL
DB_URL=envgg:PROD_DB_URL
# a workaround to maintain compatibility with other parsers
KEY=envgg:KEY
```

Quoted values can span multiple lines:

```bash
PRIVATE_KEY="-----BEGIN KEY-----
...
-----END KEY-----"
```
